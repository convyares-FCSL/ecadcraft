//! The right panel: details only, the inspector. The
//! right side mirrors the left. A permanent 56 px rail at the right edge has one labelled button
//! per tab, Device, Layout and Checks, each with a ‹ mark (› while open); Checks carries a dot
//! when there are problems. Pressing one opens the panel beside the rail on that tab, and pressing
//! it again closes it (the strip's panel buttons' rule); `]` or the header's collapse button
//! closes it too. The rail's buttons are the tabs: the panel has no tab selector.
//!
//! The panel's header names what is selected: the device's tag, its description, which symbol
//! and where it is, a Row button (its row in Project ▸ Devices) and collapse. Below it:
//! - **Device** ([`device`]): a one-line status of the device's own checks, then Identity, Parts,
//!   Where it is drawn, Datasheet values (folded), Connections, and Notes and attributes. With nothing
//!   selected, the page's properties; a wire, a cable… its properties. On a panel layout page with nothing
//!   selected, or a rail, trunking run or cut-out selected, the panel sections ([`panel_page`]).
//! - **Layout** ([`layout_tab`]): Placement, Text on the sheet, the contact table, Line and colour;
//!   for anything else the defaults that apply to it: each value from the
//!   registry with where it comes from; a badge opens Settings ▸ Standards at that key. A value set
//!   at this object's level is a field (a list for a choice), with Reset when it is overridden
//!   here; a value read from further out is grey text that goes to where it is set.
//! - **Checks** ([`checks_tab`]): This page or Project, each check with its fix and a go-to.
//!
//! While Place Symbol runs, Device and Layout describe the device about to be placed
//! instead ([`placing_view`]): its next tag, its symbol and what the click changes.
//!
//! Every titled section folds to a one-line summary ([`widgets::section`]). Grey text is read from
//! the drawing; an input box is something you set here. The rows come from the ECAD properties
//! copy ([`crate::settings::sheets::PropsShared`]; edits go through its commands as before)
//! and from this inspector's own copy. The Text panel opens over it ([`crate::shell::text_panel`]).
//!
//! **Update map** (the inspector's rows): rebuilt on a new selection, page or language, or after a change
//! that touched the selected object, its pages, its nets, the page or the project
//! (`props_changes_since`); every other commit leaves them.

pub(crate) mod checks_tab;
pub(crate) mod details;
pub(crate) mod device;
pub(crate) mod fields;
pub(crate) mod layout_tab;
pub mod page;
pub mod panel_page;
pub(crate) mod placing_view;
pub mod slash_picker;
pub mod underlay_page;
pub(crate) mod widgets;
pub use checks_tab::{ELSEWHERE, SCOPE};
pub use details::{ConnRow, DeviceDetails};
pub use device::{DRAWN_ROW, OWN_CHECKS};
pub use layout_tab::{CONTACT_TABLE, ROTATION};
pub use placing_view::CHANGES;
pub use widgets::section_name;

use crate::AppError;
use ecad_text_macros::tr;
use std::collections::{BTreeMap, BTreeSet};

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
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, RichText, pos2, vec2};

use crate::shell::Slots;
use crate::shell::app::App;
use crate::shell::cards::Card;
use crate::shell::state::RightTab;

/// The widest a value box in the Properties panel grows.
const VALUE_WIDTH: f32 = 240.0;
/// Accessible labels.
pub const TITLE: &str = "PROPERTIES";
/// The header's Row button: the device's row in Project ▸ Devices.
pub const ROW: &str = "Row";
/// The stable ids (author ids) of the header's two lines of words.
pub const HEAD_TITLE: &str = "ecad.inspector.head.title";
pub const HEAD_SUB: &str = "ecad.inspector.head.sub";
/// The header's height (tag, two lines of words).
const HEAD_H: f32 = 64.0;

/// The rail button's accessible label for `tab`.
pub fn rail_label(tab: RightTab) -> String {
    tr!("inspector.tab_tab", tab = tab.label().to_string())
}

impl App {
    /// Expand the inspector on `tab`.
    pub fn open_inspector(&mut self, tab: RightTab) {
        self.shell.state.right_tab = tab;
        self.shell.state.right_collapsed = false;
    }

    /// A rail button: open the inspector on `tab`, or close it when it is already open there (the
    /// strip's panel buttons' rule, mirrored).
    pub fn toggle_inspector(&mut self, tab: RightTab) {
        if !self.shell.state.right_collapsed && self.shell.state.right_tab == tab {
            self.shell.state.right_collapsed = true;
        } else {
            self.open_inspector(tab);
        }
    }

    /// The header's Row button: Project ▸ Devices with the device's row selected.
    pub fn show_device_row(&mut self, c: ecad_model::DeviceId) {
        self.panel.devices.selected = Some(c);
        self.show_list(crate::shell::ListsView::Devices);
    }
}

/// What a tab body draws from (split borrows of the app).
pub struct Cx<'a> {
    pub sh: &'a mut crate::settings::sheets::PropsShared,
    pub insp: &'a mut Inspector,
    pub checks: &'a [crate::checks::panel::Row],
    pub writable: bool,
    /// A check's fix may run (writable, and no old revision shown).
    pub fixes: bool,
    /// The panel's full width (for the rules between sections).
    pub full: egui::Rangef,
    /// What a check card asked for (the Checks tab's actions).
    pub panel_out: Vec<crate::pages::project_panel::Action>,
}

/// The header's words for what is selected.
fn head_words(insp: &Inspector, sh: &crate::settings::sheets::PropsShared) -> (String, String, Option<ecad_model::DeviceId>) {
    if let Some(d) = &insp.device {
        let sub: Vec<&str> = [d.description.as_str(), d.symbol_words.as_str(), d.place.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
        return (d.tag.clone(), sub.join(" \u{b7} "), d.component);
    }
    if let Some(p) = &insp.page_words {
        let title = tr!("inspector.page_number_title", p = crate::shell::left::two_digits(&p.0), title = p.1.clone());
        return (title, tr!("inspector.nothing_selected").to_string(), None);
    }
    match sh.view.sections.first() {
        Some(s) => {
            let name = device::section_name(s);
            let title = if name.is_empty() { device::kind_title(s.kind).to_string() } else { name };
            (title, String::new(), None)
        }
        None => (crate::text::label(TITLE).to_string(), String::new(), None),
    }
}

/// Draw the inspector: Page, Layout and Checks as floating cards, each in its own layer wherever it
/// sits ([`crate::shell::cards`]); the open one shows Properties (or the Text panel over it) under its
/// header. The Agent tab opens in Page's card.
pub fn show(t: &mut App, ui: &mut egui::Ui, slots: &Slots) {
    let open = !slots.right_rail && slots.right.height() > 0.0;
    let shown = if t.shell.state.right_tab == RightTab::Agent { RightTab::Device } else { t.shell.state.right_tab };
    let problems = t.checks_count().0;
    let mut pick = None;
    for tab in RightTab::ALL {
        let body = (open && tab == shown).then_some(slots.right);
        // Beside a table the one card is Properties.
        let name = match tab {
            RightTab::Device
                if t.table_shown().is_some()
                    || t.potentials_shown()
                    || t.panels_shown()
                    || t.structure_shown()
                    || t.revisions_shown()
                    || t.shell.state.workspace == crate::shell::Workspace::Library =>
            {
                tr!("commands.actions.properties").to_string()
            }
            RightTab::Device if t.shell.state.right_tab == RightTab::Agent => crate::text::label(crate::agent::panel::TITLE).to_string(),
            RightTab::Device => shows_word(t).to_string(),
            _ => tab.label().to_string(),
        };
        let summary = if tab == RightTab::Checks && problems > 0 { problems.to_string() } else { String::new() };
        // The header's name for tests and screen readers, as the rail's buttons had.
        let label = rail_label(tab);
        let head = crate::shell::left::CardHead { card: Card::of_right(tab), name: &name, summary: &summary, label: Some(&label), items: Vec::new() };
        if crate::shell::left::card_layer(t, ui, slots, head, body, |t, ui, _| body_of(t, ui, slots)) {
            pick = Some(tab);
        }
    }
    if let Some(tab) = pick {
        t.toggle_inspector(tab);
    }
}

/// The open card's body: Properties, the Text panel, the Agent panel, or the Library's details.
fn body_of(t: &mut App, ui: &mut egui::Ui, slots: &Slots) {
    let s = ecad_widgets::SHELL;
    // What the open card's content asks for; views that do not say take the room there is.
    let card = Card::of_right(t.shell.state.right_tab).index();
    t.shell.state.card_want[card] = 0.0;
    let mut content_h = None;
    let rect = slots.right.shrink2(vec2(ecad_widgets::tokens::line::HAIRLINE_PX, 0.0));
    if t.shell.state.text_panel {
        crate::shell::text_panel::show(t, ui, rect);
        return;
    }
    // The Agent tab: the Agent panel, in every state of agent access.
    if t.shell.state.right_tab == RightTab::Agent {
        crate::agent::panel::show(t, ui, rect);
        return;
    }
    // The Library's right panel holds a symbol's details.
    if t.shell.state.workspace == crate::shell::Workspace::Library {
        // The card's own head says Properties: the body is the picked symbol or title block item.
        let body = Rect::from_min_max(pos2(rect.left() + space::L, rect.top() + space::S), pos2(rect.right() - space::M, rect.bottom()));
        crate::shell::in_rect(ui, body, crate::library::details::DETAILS, |ui| {
            egui::ScrollArea::vertical().id_salt("library.details.scroll").auto_shrink([false, false]).show(ui, |ui| t.library_right(ui));
        });
        return;
    }
    // Project workspace: the selected row with its own head, its
    // properties and its own checks (`lists::detail`); the Checks tab stays the check list.
    // A panel layout page with nothing selected shows its enclosure the same way, whichever card is open.
    let enclosure_page = t.shell.state.right_tab != RightTab::Checks && t.sync_panel_page_enclosure();
    if (t.table_shown().is_some() || t.potentials_shown() || t.panels_shown() || t.structure_shown() || t.revisions_shown() || enclosure_page)
        && t.shell.state.right_tab != RightTab::Checks
    {
        // The inspector keeps following the page's selection meanwhile.
        if t.project_open() {
            sync(t);
        }
        crate::workspace::detail::show(t, ui, rect);
        return;
    }
    if t.project_open() {
        sync(t);
    }
    // One cable selected on a page: the same panel as Wiring ▸ Cables shows for it.
    if t.shell.state.right_tab != RightTab::Checks
        && let Some(row) = t.draw_cable_row()
    {
        crate::workspace::detail::show_with(t, ui, rect, Some(crate::workspace::detail::Selected::Cable(row)));
        return;
    }
    let writable = t.project_open() && !t.header().read_only;
    // A check's fix writes the live project: never while an old revision is shown read-only
    // (the guard the drawer's Checks list had, as `shell/mod.rs` and the wheel keep it).
    let fixes = {
        let h = t.header();
        h.name.is_some() && !h.read_only && t.panel.revision.is_none()
    };
    // The device about to be placed, on Device and Layout.
    let placing = if t.shell.state.right_tab == RightTab::Checks { None } else { placing_view::of(t) };
    // While Cable slash runs, the cable picker.
    t.sync_slash_picker();
    let slash = t.shell.state.right_tab != RightTab::Checks && placing.is_none() && t.slash_running();
    let picker = t.shell.slash_picker.clone();
    let mut slash_pick = None;
    let standard = match placing {
        Some(_) => {
            let words = t.standard_words();
            tr!(
                "inspector.words_built_in",
                words = (words.trim_start_matches(tr!("inspector.standard")).trim_end_matches(tr!("inspector.built_in"))).to_string()
            )
        }
        None => String::new(),
    };
    // On a generated page with nothing selected, the Page tab.
    let generated = if placing.is_none() && t.shell.state.right_tab != RightTab::Checks && t.settings.inspector.device.is_none() {
        page::current(t)
    } else {
        None
    };
    // On a panel layout page with nothing or one rail, run or cut-out selected, its sections.
    let panel_view =
        if placing.is_none() && generated.is_none() && t.shell.state.right_tab != RightTab::Checks && t.settings.inspector.device.is_none() {
            panel_page::current(t)
        } else {
            None
        };
    // On a page with a drawing from 3D and nothing selected, its section.
    let underlay_view = if placing.is_none()
        && generated.is_none()
        && panel_view.is_none()
        && t.shell.state.right_tab != RightTab::Checks
        && t.settings.inspector.device.is_none()
    {
        underlay_page::current(t)
    } else {
        None
    };
    let props = t.props.clone();
    let Ok(mut sh) = props.lock() else { return };
    sh.frames += 1;
    // The header: what is selected, its Row button and collapse.
    // Layout follows the Page card, which names what is shown: no second header.
    let head_h = if t.shell.state.right_tab == RightTab::Layout && placing.is_none() && generated.is_none() { 0.0 } else { HEAD_H };
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), head_h));
    let (title, sub, device) = match &placing {
        Some(p) => {
            let (title, sub) = p.head();
            (title, sub, None)
        }
        None => match (&generated, &panel_view) {
            (Some(v), _) => {
                let (a, b) = page::head_words(v);
                (a, b, None)
            }
            (None, Some(v)) => {
                let (a, b) = panel_page::head_words(v);
                (a, b, None)
            }
            (None, None) => match &underlay_view {
                Some(v) => {
                    let (a, b) = underlay_page::head_words(v);
                    (a, b, None)
                }
                None => head_words(&t.settings.inspector, &sh),
            },
        },
    };
    let accent = placing.is_some();
    let mut row = false;
    if head_h > 0.0 {
        row = crate::shell::in_rect(ui, head.shrink2(vec2(space::L, space::S)), "ecad.shell.right.head", |ui| {
            header(ui, &title, &sub, device.is_some(), accent)
        });
        ui.painter().hline(
            rect.x_range(),
            head.bottom() - 0.5,
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        );
    }
    let body = Rect::from_min_max(pos2(rect.left() + space::L, head.bottom()), pos2(rect.right() - space::L, rect.bottom()));
    let full = rect.x_range();
    let mut acts = Vec::new();
    let mut panel_acts = Vec::new();
    match t.shell.state.right_tab {
        _ if generated.is_some() => {
            if let Some(v) = &generated {
                content_h = Some(crate::shell::in_rect(ui, body, "ecad.shell.right.page", |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("ecad.shell.right.page.scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            page::show(t, ui, v, writable, full);
                            ui.add_space(space::XL);
                        })
                        .content_size
                        .y
                }));
            }
        }
        _ if panel_view.is_some() => {
            if let Some(v) = &panel_view {
                content_h = Some(crate::shell::in_rect(ui, body, "ecad.shell.right.panel", |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("ecad.shell.right.panel.scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            panel_page::show(t, ui, v, writable, full);
                            ui.add_space(space::XL);
                        })
                        .content_size
                        .y
                }));
            }
        }
        _ if underlay_view.is_some() => {
            if let Some(v) = &underlay_view {
                content_h = Some(crate::shell::in_rect(ui, body, "ecad.shell.right.underlay", |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("ecad.shell.right.underlay.scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            underlay_page::show(t, ui, v, writable, full);
                            ui.add_space(space::XL);
                        })
                        .content_size
                        .y
                }));
            }
        }
        RightTab::Checks => {
            if t.project_open() && t.lists_shows_checks() {
                // Project ▸ Check list shows the same rows: one place at a time.
                crate::shell::in_rect(ui, body, "ecad.shell.right.checks", |ui| {
                    ecad_widgets::prim::read_value(ui, crate::text::label(crate::shell::CHECKS_IN_LISTS))
                });
            } else if t.project_open() {
                let page = t.panel.active;
                let insp = &mut t.settings.inspector;
                let panel = &mut t.panel.checks;
                panel_acts = crate::shell::in_rect(ui, body, "ecad.shell.right.checks", |ui| {
                    checks_tab::show(ui, panel, &mut insp.checks_project, page, fixes, body)
                });
            }
        }
        tab => {
            let mut cx =
                Cx { sh: &mut sh, insp: &mut t.settings.inspector, checks: t.panel.checks.rows(), writable, fixes, full, panel_out: Vec::new() };
            content_h = Some(crate::shell::in_rect(ui, body, "ecad.shell.right.body", |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("ecad.shell.right.scroll", tab.label()))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(p) = &placing {
                            placing_view::show(ui, &mut cx, p, &standard);
                        } else if slash {
                            slash_pick = slash_picker::show(ui, &picker);
                        } else if tab == RightTab::Layout {
                            layout_tab::show(ui, &mut cx, &mut acts);
                        } else {
                            device::show(ui, &mut cx, &mut acts);
                        }
                        ui.add_space(space::XL);
                    })
                    .content_size
                    .y
            }));
            panel_acts = std::mem::take(&mut cx.panel_out);
        }
    }
    drop(sh);
    // Properties (the Page card) takes the room there is; Layout and Checks ask for their content's height.
    if let Some(h) = content_h.filter(|_| card != crate::shell::cards::Card::Page.index()) {
        t.shell.state.card_want[card] = head_h + h;
    }
    if let Some(i) = slash_pick {
        t.slash_pick(i);
    }
    if row && let Some(c) = device {
        t.show_device_row(c);
    }
    for a in acts {
        t.inspector_action(a);
    }
    for a in panel_acts {
        t.panel_action(a);
    }
}

/// The header: the tag (or what is selected) and its words, and a device's Row button at the right;
/// `accent` draws the title in the accent colour (a device not placed yet). The card's chevron and
/// "…" menu close it. Returns whether Row was pressed.
fn header(ui: &mut egui::Ui, title: &str, sub: &str, row: bool, accent: bool) -> bool {
    let mut out = false;
    ui.horizontal_top(|ui| {
        let right_w = if row { 64.0 } else { 0.0 };
        let text_w = (ui.available_width() - right_w).max(60.0);
        ui.vertical(|ui| {
            ui.set_width(text_w);
            let ink = if accent { ecad_widgets::color(ecad_widgets::SHELL.accent_text) } else { widgets::text() };
            let t = ui.add(egui::Label::new(widgets::rich(ui, title, ui_type::TITLE, ink)).truncate());
            ecad_widgets::prim::author_id(&t, HEAD_TITLE);
            if !sub.is_empty() {
                let s = ui.add(egui::Label::new(widgets::rich(ui, sub, ui_type::SMALL, widgets::text_2())).wrap());
                ecad_widgets::prim::author_id(&s, HEAD_SUB);
            }
        });
        if row {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let b = ui
                    .add(ecad_widgets::prim::Button::new(crate::text::label(ROW)).small())
                    .on_hover_text(tr!("inspector.open_its_row_in_project_devices"));
                out = b.clicked();
            });
        }
    });
    out
}

/// The word on the rail's first button: what the properties panel shows:
/// `Page` for a page or a generated page, `Device` for a device, `Wire`, `Cable` and so on for
/// the other selections. The button's accessible name stays [`rail_label`].
pub fn shows_word(t: &mut App) -> &'static str {
    // In the Project workspace the panel shows the
    // selected row of the tab shown: `Cable` on Cables, `Wire` on Wires, `Device` on Devices,
    // else `Properties`.
    if t.table_shown().is_some() {
        return match t.shell.lists {
            crate::shell::ListsView::Cables => tr!("cables.list.cable"),
            crate::shell::ListsView::Wires => tr!("cables.list.wire"),
            crate::shell::ListsView::Devices => tr!("commands.actions.device"),
            _ => tr!("commands.actions.properties"),
        };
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
        Some(SectionKind::Box) => tr!("inspector.box"),
        Some(SectionKind::JumperBar) => tr!("inspector.device.jumper_bar"),
        Some(SectionKind::Objects) => tr!("inspector.objects"),
        Some(_) => RightTab::Device.label(),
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
    Symbol(ecad_model::DeviceId, RepresentationId),
    Wire(ecad_model::WireId),
}

/// One default as the inspector shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub key: &'static str,
    pub label: String,
    pub value: String,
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
    pub label: &'static str,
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

/// The connector rows for symbol `rep` of `c`: Pins, each drawn half's
/// Description, Maker, Part number and Location, and for a pin symbol its Pin and Mate.
fn connector_rows(doc: &ecad_model::Document, c: ecad_model::DeviceId, rep: RepresentationId) -> Vec<ConnectorRow> {
    use ecad_electrical::connectors as cn;
    use ecad_electrical::symbols::Side;
    if !cn::connector_of(doc, c).is_some_and(|x| x.mating) {
        return Vec::new();
    }
    let d = cn::drawn(doc, c);
    let mut out = vec![ConnectorRow {
        key: "pins".into(),
        heading: None,
        label: tr!("commands.run.pins"),
        value: cn::pin_count(doc, c, &d).to_string(),
        origin: if cn::pins_prop(doc, c).is_some() { tr!("cables.editor.set_here") } else { tr!("inspector.from_symbols") },
        set: Some(ConnectorSet::Property { component: c, key: cn::PINS_KEY.to_string() }),
        goto: Vec::new(),
    }];
    let mut cache = ecad_electrical::locations::BoxCache::default();
    for h in cn::half_rows(doc, c, &mut cache) {
        let Some(letter) = h.side.letter() else { continue };
        let own = |f: &str| cn::half_prop(doc, c, h.side, f).is_some();
        let row = |field: &'static str, label: &'static str, value: Option<String>, origin: &'static str, heading: Option<String>| ConnectorRow {
            key: format!("half.{letter}.{field}"),
            heading,
            label,
            value: value.unwrap_or_else(|| "?".into()),
            origin,
            set: Some(ConnectorSet::Property { component: c, key: format!("half.{letter}.{field}") }),
            goto: Vec::new(),
        };
        let desc_origin = if own("description") {
            tr!("cables.editor.set_here")
        } else if doc
            .display()
            .keys()
            .any(|k| ecad_model::naming::keys::in_area(k, ecad_model::naming::keys::Area::Connector) && k.ends_with(".description"))
        {
            tr!("inspector.device.from_project")
        } else {
            tr!("inspector.from_standard")
        };
        // The half's override, else the connector's stored value.
        let loc_origin = match h.location.source {
            ecad_electrical::locations::Source::Override => tr!("cables.editor.set_here"),
            ecad_electrical::locations::Source::Device => tr!("inspector.from_device"),
            _ => "none",
        };
        out.push(row("description", tr!("cables.editor.description"), h.description.clone(), desc_origin, Some(h.tag.clone())));
        out.push(row(
            "maker",
            tr!("cables.editor.maker"),
            h.maker.clone(),
            if own("maker") { tr!("cables.editor.set_here") } else { tr!("properties.none") },
            None,
        ));
        out.push(row(
            "part_number",
            tr!("cables.editor.part_number"),
            h.part_number.clone(),
            if own("part_number") { tr!("cables.editor.set_here") } else { tr!("properties.none") },
            None,
        ));
        out.push(row("location", tr!("cables.editor.location"), h.location.value.clone(), loc_origin, None));
    }
    // A pin symbol: its pin, and where its mate is.
    let Some(r) = doc.representations().get(&rep) else { return out };
    if ecad_electrical::symbols::reps::rep_type(doc, r) == ecad_model::PartRole::Pin {
        let t = r.connection_points.keys().next().copied();
        let name = t.and_then(|t| doc.connection_points().get(&t)).and_then(|x| x.label.as_ref().map(ToString::to_string)).unwrap_or_default();
        out.push(ConnectorRow {
            key: "pin".into(),
            heading: None,
            label: tr!("inspector.pin"),
            value: name.clone(),
            origin: tr!("cables.editor.set_here"),
            set: Some(ConnectorSet::PinName { component: c, pin: name.clone() }),
            goto: Vec::new(),
        });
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
            out.push(ConnectorRow { key: "mate".into(), heading: None, label: tr!("inspector.mate"), value, origin: "derived", set: None, goto });
        }
    }
    out
}

/// What the inspector asks the app for.
#[derive(Debug, Clone, PartialEq)]
pub enum InspectorAction {
    /// Open Settings ▸ Standards at this key.
    Standards(&'static str),
    /// Run this `setdefault` (or a wire's `category`) line, or say why it could not be written (the row's
    /// key, for its refusal).
    Run(&'static str, Result<String, AppError>),
    /// Select every placement of the device.
    Placements(Vec<RepresentationId>),
    /// Run this command line (a connector row's edit), or say why it could not be written.
    RunLine(Result<String, AppError>),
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
    seen: Option<(u64, u64, Option<PageId>, Vec<ecad_engine::cad::Handle>, &'static str)>,
    /// The device's placements (its symbols), for "Select all placements".
    placements: Vec<RepresentationId>,
    /// A connector's Halves group and the selected pin's rows.
    pub connector: Vec<ConnectorRow>,
    connector_edits: BTreeMap<String, String>,
    /// The values being typed, by key.
    edits: BTreeMap<&'static str, String>,
    /// A refusal per key.
    pub errors: BTreeMap<&'static str, String>,
    /// Full builds of the rows (tests: the update map).
    pub rebuilds: u64,
    /// The selected device's part set, read only; empty when it has
    /// no part lines.
    pub parts: Vec<ecad_electrical::reports::bom::PartSetRow>,
    /// "update available" for the selected symbol.
    pub symbol_update: Option<SymbolUpdate>,
    /// The selected symbol's own texts (its Texts section).
    pub texts: Option<SymbolTexts>,
    /// What the Device and Layout tabs show about one selected device.
    pub device: Option<DeviceDetails>,
    /// With nothing selected, the page's number and title (the header).
    pub page_words: Option<(String, String)>,
    /// The folded sections' ids (`!id` for one that starts folded and was opened).
    pub folded: BTreeSet<String>,
    /// A click on the device's status pill: scroll to its check cards, at the end of the panel, next frame.
    pub scroll_to_checks: bool,
    /// The Checks tab shows the whole project (else this page).
    pub checks_project: bool,
}

/// The kinds of a symbol's own texts.
const SYMBOL_KINDS: [TextKind; 4] = [TextKind::Tag, TextKind::PointLabel, TextKind::Description, TextKind::PartNumber];

/// A value as the inspector shows it: a show word in words, else as the Standards table.
fn shown(e: &Entry, r: &ecad_model::registry::Resolved<'_>) -> String {
    if e.key.ends_with(".show") {
        use ecad_model::look::Shown;
        return match <Shown as ecad_model::Word>::parse(r.word()).unwrap_or_default() {
            Shown::Off => tr!("inspector.layout_tab.hidden").into(),
            Shown::First => tr!("inspector.shown_on_the_first_of_each").into(),
            Shown::On => tr!("inspector.shown_on_the_page").into(),
        };
    }
    crate::settings::standards_list::value_shown(e, &crate::settings::standards_list::value_text(e, r))
}

/// A style choice's row: the chosen style's name, the catalogue's styles, and the
/// warning of an own choice naming no style.
fn style_row(
    doc: &ecad_model::Document, e: &Entry, cat: &ecad_model::registry::styles::Catalogue, scope: Scope, r: &ecad_model::registry::Resolved<'_>,
) -> (String, Vec<(String, String)>, Option<String>) {
    use ecad_electrical::styles;
    use ecad_model::registry::styles::{chosen, exists, name, rows};
    // A wire's category with where it comes from.
    if e.key == ecad_model::connectivity::wiring::WIRE_CATEGORY
        && let Some(c) = scope.conductor
    {
        let draws = styles::wire::WireDraws::new(doc);
        let (id, from) = draws.category(doc, c);
        let list = rows(doc, cat).into_iter().map(|r| (r.id.text(), r.name)).collect();
        let name = id.as_ref().map(|i| name(doc, cat, i));
        let value = match (name, from) {
            (Some(n), styles::wire::CategoryFrom::Potential(p)) => {
                tr!("inspector.n_from_potential_p", n = n.to_string(), p = p.to_string())
            }
            (Some(n), styles::wire::CategoryFrom::Project) => tr!("inspector.n_project_default", n = n.to_string()),
            (Some(n), styles::wire::CategoryFrom::Standard) => tr!("inspector.n_standard_default", n = n.to_string()),
            (Some(n), _) => n,
            (None, _) => tr!("cables.editor.none").into(),
        };
        let own = doc.wires().get(&c).and_then(|x| x.wire_type.as_ref());
        let dangling = own.filter(|t| !exists(doc, cat, t)).map(|_| tr!("inspector.not_found_drawn_without_a_category").to_string());
        let _ = r;
        return (value, list, dangling);
    }
    let id = chosen(doc, e, scope);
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
    parts: Vec<ecad_electrical::reports::bom::PartSetRow>,
    update: Option<SymbolUpdate>,
    device: Option<DeviceDetails>,
    page_words: Option<(String, String)>,
    texts: Option<SymbolTexts>,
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
    /// "Tag", "Label A1".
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
fn symbol_texts(doc: &ecad_model::Document, c: ecad_model::DeviceId, rep: RepresentationId) -> Option<SymbolTexts> {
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
    for d in &def.connection_points {
        let Some((t, x)) = doc.connection_points_of(c).find(|(_, x)| x.key.as_ref() == Some(&d.key)) else { continue };
        let Some(label) = x.label.as_ref().map(ToString::to_string) else { continue };
        if !seen.insert(label.clone()) {
            continue;
        }
        rows.push(row(tr!("inspector.texts.label", label = label), Some(t), r.texts.label(&d.key)));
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
        What::Symbol(c, rep) => {
            deps.insert(ObjectRef::Device(c));
            let mut es: Vec<&'static Entry> = Vec::new();
            // A Style row per text kind, chosen for the device.
            for k in SYMBOL_KINDS {
                es.push(ecad_drawing_style::text::style_entry(k));
                es.extend(ecad_drawing_style::text::show_entry(k));
            }
            let starter = doc
                .devices()
                .get(&c)
                .and_then(|c| c.definition)
                .and_then(|d| doc.definitions().get(&d))
                .and_then(ecad_electrical::symbols::catalogue::of_definition);
            es.extend(starter.and_then(|s| defaults::symbols::prefix_entry(s.key)));
            (Scope::symbol(doc, rep), es, Some((Level::Object, Target::Symbol(rep))))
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
    let rows = entries
        .into_iter()
        .map(|e| {
            let r = ecad_model::registry::resolve(doc, e, scope);
            // A style choice is set on the device (its component), not on one symbol.
            let target = match (e.kind, here) {
                (Kind::Style(_), Some((Level::Object, Target::Symbol(_)))) => match what {
                    What::Symbol(c, _) => Some((Level::Object, Target::Device(c))),
                    _ => here,
                },
                _ => here,
            };
            let (value, styles, dangling) = match e.kind {
                Kind::Style(cat) => style_row(doc, e, cat, scope, &r),
                _ => (shown(e, &r), Vec::new(), None),
            };
            Row {
                key: e.key,
                label: e.label.to_string(),
                value,
                from: r.from,
                here: target.filter(|(l, _)| e.allows(*l)),
                choices: match e.kind {
                    Kind::Choice(w) => w,
                    Kind::Flag => ecad_model::naming::words::FLAG_WORDS,
                    _ => &[],
                },
                styles,
                dangling,
            }
        })
        .collect();
    let placements = match what {
        What::Symbol(c, _) => doc.representations_of(Subject::Device(c)).map(|(id, _)| id).collect(),
        _ => Vec::new(),
    };
    let connector = match what {
        What::Symbol(c, rep) => connector_rows(doc, c, rep),
        _ => Vec::new(),
    };
    // The part set reads the device's own properties (already a dependency).
    let parts = match what {
        What::Symbol(c, _) => ecad_electrical::reports::bom::part_set(doc, c),
        _ => Vec::new(),
    };
    let update = match what {
        What::Symbol(_, rep) => {
            ecad_electrical::symbols::graphics::update_available(doc, rep).map(|(_, shown, newest)| SymbolUpdate { rep, shown, newest })
        }
        _ => None,
    };
    // The Device and Layout tabs' copy of one device.
    let device = match what {
        What::Symbol(c, rep) => Some(details::build(doc, c, rep, &SYMBOL_KINDS, &mut deps)),
        _ => None,
    };
    let page_words = match what {
        What::Page(pg) => Some(details::page_words(doc, pg)),
        _ => None,
    };
    let texts = match what {
        What::Symbol(c, rep) => symbol_texts(doc, c, rep),
        _ => None,
    };
    Built { rows, deps, placements, connector, parts, update, device, page_words, texts }
}

/// Bring the inspector's rows up to date (its update map).
fn sync(t: &mut App) {
    let Some(p) = t.project.clone().filter(|p| p.is_attached(&t.cad.session)) else {
        let i = &mut t.settings.inspector;
        (i.rows, i.what, i.seen, i.device, i.page_words) = (Vec::new(), None, None, None, None);
        i.texts = None;
        return;
    };
    let owned = t.cad.session.state().is_ok_and(|st| t.cad.session.ext.owner_of(st.uid).is_some());
    let selection = if owned { t.cad.session.selection() } else { Vec::new() };
    let serial = t.seen.project_serial;
    let language = crate::text::current();
    let i = &mut t.settings.inspector;
    let seen = i.seen.clone();
    let deps = i.deps.clone();
    let built = p.read(&mut t.cad.session, |p, _| {
        let page = p.active_page();
        let count = p.change_count();
        let same = seen.as_ref().is_some_and(|(s, _, pg, sel, lang)| *s == serial && *pg == page && *sel == selection && *lang == language);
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
        let what = page.and_then(|pg| what_of(p, pg, &selection));
        (count, Some((page, what, what.map(|w| rows_for(doc, w)))))
    });
    let Ok((count, fresh)) = built else { return };
    match fresh {
        None => {
            if let Some(s) = &mut i.seen {
                s.1 = count;
            }
        }
        Some((page, what, rows)) => {
            if what != i.what {
                i.edits.clear();
                i.errors.clear();
            }
            i.what = what;
            let b = rows.unwrap_or_default();
            (i.rows, i.deps, i.placements, i.connector, i.parts, i.symbol_update) = (b.rows, b.deps, b.placements, b.connector, b.parts, b.update);
            i.texts = b.texts;
            (i.device, i.page_words) = (b.device, b.page_words);
            i.connector_edits.clear();
            i.rebuilds += 1;
            i.seen = Some((serial, count, page, selection, language));
        }
    }
}

/// What the selection on `page` is, for the inspector: nothing selected is the page; one symbol
/// (or its tag text) is that symbol; one wire (its line or its label) is that wire; anything else
/// shows no defaults.
fn what_of(p: &ecad_engine::Project, page: PageId, selection: &[ecad_engine::cad::Handle]) -> Option<What> {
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
                    Subject::Device(c) => What::Symbol(c, rid),
                    Subject::Wire(w) => What::Wire(w),
                    // A drawn line shows the wire it carries; a loose line carries none.
                    Subject::Route(x) => What::Wire(ecad_electrical::wires::routes::wire_of_route(doc, x)?),
                    Subject::Cable(_) | Subject::Aid(_) => return None,
                },
                None => return None,
            },
            Mapped::Tag(r) | Mapped::Marker(r, _) | Mapped::DeviceReference(r) => match doc.representations().get(&r).map(|x| x.subject) {
                Some(Subject::Device(c)) => What::Symbol(c, r),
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
                        // A wire's category runs `category` (it may set the potential).
                        let line = match target {
                            Target::Wire(c) if row.key == ecad_model::connectivity::wiring::WIRE_CATEGORY => {
                                let p = ecad_electrical::wires::commands::nets::CategoryParams {
                                    wire: Some(c),
                                    value: Some(Some(id.clone())),
                                    ..Default::default()
                                };
                                ecad_engine::commands::line::<ecad_electrical::wires::commands::nets::Category>(&p).map_err(AppError::from)
                            }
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
                ui.label(RichText::new(row.label).small().color(weak));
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
                    let r = TextEntry::new(buf, row.label).author_id(&id).width(width).show(ui);
                    if r.lost_focus() && buf.trim() != row.value.trim() {
                        out.push(InspectorAction::RunLine(set.line(buf).map_err(AppError::from)));
                    }
                }
                _ => {
                    let r = ui.add(egui::Label::new(RichText::new(&row.value).color(weak)).sense(egui::Sense::click()));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, row.label));
                    ecad_widgets::prim::author_id(&r, &id);
                    if r.clicked() && !row.goto.is_empty() {
                        out.push(InspectorAction::Placements(row.goto.clone()));
                    }
                }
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
            InspectorAction::Standards(key) => self.open_standards(Some(key)),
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
            InspectorAction::RunLine(line) => {
                if let Some(e) = line.map_or_else(|e| Some(e.to_string()), |line| self.run_line(&line)) {
                    self.cad.session.echo(e.to_string());
                }
            }
            InspectorAction::UpdateSymbol(rep) => {
                if let Err(e) = self.update_symbol(rep) {
                    self.cad.session.echo(e.to_string());
                }
            }
            InspectorAction::Compare(rep) => self.compare_symbol(rep),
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
