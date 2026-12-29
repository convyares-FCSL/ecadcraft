//! The tool strip ("Tool strip (Draw)"): 56 px at the window's left edge, buttons
//! 54 × 44 with an 18 px icon over a 10 px label. Top to bottom:
//!
//! 1. the panels, Book, Devices and History, each with a › mark (‹ while open);
//! 2. a double divider;
//! 3. the tool groups: Select, Draw, Text | Device, Terminal, PLC | Wire, Cable | Location; on a panel
//!    layout page Select, Draw, Text | Device, Rail, Trunking | Cut-out, Dimension (the set follows the open
//!    page's kind, [`ToolGroup::on_strip`]);
//! 4. at the foot, the Snap, Grid and Ortho toggles.
//!
//! In a window too short for all of it the toggles follow the groups instead of the foot, and the
//! strip scrolls with the mouse wheel; nothing is drawn over anything else.
//!
//! Every group from Draw to Location carries a flyout's corner mark. A click starts the group's
//! last-used tool; hovering opens its flyout: the group's name and key,
//! a row per item with its icon and key cap, the last-used tool lit, a placeholder greyed in
//! place with its hover saying why, and for some groups a note and a link at the foot (Terminal:
//! the Terminal manager). A group with a key (V D T C) starts its last-used tool, and pressed
//! again steps to the next; W always starts Wire. The toggles flip the page view's snap, grid and ortho modes; hovering one
//! opens its popout ([`crate::shell::toggles`]).
//!
//! The groups and their items come from the action table
//! ([`crate::commands::actions`]): an item is an action with a group (a tool, a window action, or a
//! placeholder for a tool that has no command yet).
//!
//! [`ToolStrip`] also keeps other state between frames: the open wheel and the intent
//! line's cache and refusal; and what placing and the connector builder hold.

use crate::commands::actions::{self, Action, ToolGroup};
use ecad_text_macros::tr;
use ecad_widgets::tokens::ui_type::TypeStyle;
use ecad_widgets::tokens::{Icon, line, size, space};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::app::App;
use crate::shell::{LeftTab, bar};

/// A shortcut's key cap, and the link row at the foot of the menu.
const KEYCAP_H: f32 = 18.0;
const LINK_H: f32 = 26.0;

/// A tool group as the strip shows it.
#[derive(Debug, Clone, Copy)]
pub struct Group {
    pub group: ToolGroup,
    /// The binding id of its key ([`crate::shell::keymap`]), if it keeps one.
    pub bind: Option<&'static str>,
    pub icon: Icon,
    /// Its accessible label: with the key when it has one (`Wire (W)`), else `Terminal group`
    /// (its tools' own labels stay unique).
    pub label: &'static str,
    /// What its key starts.
    pub key_starts: KeyStarts,
}

/// What a group's key starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStarts {
    /// The group's last-used tool; pressed again while that tool runs, the next one.
    LastUsed,
    /// Always the group's first tool (W is always Wire).
    First,
}

impl Group {
    /// Its tools, in flyout order (the action table's).
    pub fn tools(&self) -> Vec<&'static Action> {
        self.group.tools()
    }

    /// Its key's letter, when its first chord is a single letter.
    pub fn letter(&self) -> Option<char> {
        let w = self.bind.and_then(crate::shell::keymap::first_words)?;
        let mut cs = w.chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) => Some(c),
            _ => None,
        }
    }

    /// Its accessible label: its name with its key as bound now, or the fixed label of a group without one.
    pub fn shown_label(&self) -> String {
        match self.bind.and_then(crate::shell::keymap::first_words) {
            Some(k) => format!("{} ({k})", crate::text::label(self.group.name())),
            None => crate::text::label(self.label).to_string(),
        }
    }
}

const fn group(group: ToolGroup, bind: Option<&'static str>, label: &'static str) -> Group {
    Group { group, bind, icon: group.icon(), label, key_starts: KeyStarts::LastUsed }
}

/// A group whose key always starts its first tool.
const fn first_on_key(g: Group) -> Group {
    Group { key_starts: KeyStarts::First, ..g }
}

/// Every group, in strip order: the schematic set, then the panel layout set's own groups.
pub const GROUPS: [Group; 14] = [
    group(ToolGroup::Select, Some("tool.select"), "Select (V)"),
    group(ToolGroup::Draw, Some("tool.draw"), "Draw (D)"),
    group(ToolGroup::Text, Some("tool.text"), "Text (T)"),
    group(ToolGroup::Device, None, "Device group"),
    group(ToolGroup::TerminalBlock, None, "Terminal group"),
    group(ToolGroup::Plc, None, "PLC group"),
    first_on_key(group(ToolGroup::Wire, Some("tool.wire"), "Wire (W)")),
    group(ToolGroup::Cable, Some("tool.cable"), "Cable (C)"),
    group(ToolGroup::Location, None, "Location group"),
    group(ToolGroup::PanelDevice, None, "Panel device group"),
    group(ToolGroup::Rail, None, "Rail group"),
    group(ToolGroup::Trunking, None, "Trunking group"),
    group(ToolGroup::CutOut, None, "Cut-out group"),
    group(ToolGroup::Dimension, None, "Dimension group"),
];

/// The panels the strip opens, in order, with their icons.
pub const PANELS: [(LeftTab, Icon); 4] =
    [(LeftTab::Pages, Icon::Book), (LeftTab::Devices, Icon::DeviceGrid), (LeftTab::SymbolLibrary, Icon::Place), (LeftTab::History, Icon::History)];

/// The toggles at the foot: label, icon, the page view's command.
pub const TOGGLES: [(&str, Icon, &str); 3] = [("Snap", Icon::Snap, "snap"), ("Grid", Icon::Grid, "grid"), ("Ortho", Icon::Ortho, "ortho")];

/// The width the strip and the inspector's rail need for their labels in the language shown: the
/// widest of the group names, panel tabs, toggles and rail words, with a margin each side; never less
/// than the strip's own width.
pub(crate) fn bar_width(ui: &egui::Ui) -> f32 {
    let rail = [
        tr!("commands.actions.device"),
        tr!("reports.detail.layout"),
        tr!("cables.list.checks"),
        tr!("cables.list.cable"),
        tr!("cables.list.wire"),
        tr!("commands.actions.properties"),
        tr!("cables.detail.page"),
        tr!("inspector.box"),
        tr!("inspector.device.jumper_bar"),
        tr!("inspector.objects"),
    ];
    let words = GROUPS
        .iter()
        .map(|g| crate::text::label(g.group.name()))
        .chain(PANELS.iter().map(|(tab, _)| crate::text::label(tab.label())))
        .chain(TOGGLES.iter().map(|(label, _, _)| crate::text::label(label)))
        .chain(rail);
    let widest = words.map(|w| bar::text_width(ui, w, LABEL)).fold(0.0, f32::max);
    (widest + 2.0 * (MARK_ROOM + GAP)).max(size::TOOL_STRIP).ceil()
}

/// A strip or rail button's width in a bar `bar` wide.
pub(crate) fn button_width(bar: f32) -> f32 {
    (bar - 2.0 * GAP).max(size::TOOL_BUTTON_W)
}

/// The flyout's accessible label for group `g`.
pub fn flyout_label(g: &Group) -> String {
    tr!("shell.tool_strip.label_tools", label = g.shown_label())
}

/// The panel button's accessible label for `tab`.
pub fn panel_label(tab: LeftTab) -> String {
    tr!("shell.tool_strip.tab_panel", tab = crate::text::label(tab.label()).to_string())
}

/// The 10 px label under a button's icon.
const LABEL: TypeStyle = TypeStyle { size: size::TOOL_LABEL, line: 12.0, weight: 400 };
/// Space between buttons.
const GAP: f32 = 2.0;
/// The room a centred label leaves on each side of its button: the flyout's corner mark (its inset
/// and size, [`corner_mark`]) and a gap, so a long label never touches the mark.
const MARK_ROOM: f32 = 9.0;
/// The smallest a strip or rail label gets (in points) before it may run past its button.
const SMALLEST_LABEL: f32 = 8.0;

/// The strip's state: each group's last-used tool, the open flyout, and the group whose tool
/// the last group key started (pressing it again steps); and the wheel and intent line.
#[derive(Debug, Clone, Default)]
pub struct ToolStrip {
    pub last: [usize; 14],
    pub flyout: Option<usize>,
    /// The toggle (index in [`TOGGLES`]) whose popout is open.
    pub popout: Option<usize>,
    stepping: Option<usize>,
    /// The wheel, while it is open.
    pub wheel: Option<crate::shell::wheel::Open>,
    /// A command was running at the end of the last frame (a right-click then finishes its step
    /// and opens no wheel).
    pub was_running: bool,
    /// The intent line's state, and its text last frame (tests read it).
    pub intent: crate::shell::intent::Intent,
    /// Multi-wire's boxes in the tool card.
    pub(crate) wire_set: crate::shell::wire_set::Boxes,
    /// Terminal's boxes in the tool card.
    pub(crate) terminal: crate::shell::terminal_card::Boxes,
    /// The Location Box tool that runs draws for a function; and what its lines in the tool card were last read from.
    pub(crate) box_function: bool,
    pub(crate) box_read: Option<crate::shell::box_card::Read>,
    /// Add Reference's boxes in the tool card.
    pub(crate) reference: crate::shell::reference_card::Boxes,
    pub intent_text: String,
    /// What is kept of placing a symbol between frames.
    pub placing: crate::shell::placing::State,
    /// What is typed and unfolded in the Symbol library card, and the project's symbols it lists.
    pub symbol_library: crate::shell::symbol_library::SymbolList,
    pub symbols: crate::shell::symbol_library::ProjectSymbols,
    /// The connector builder's answers while Device ▸ Connector runs.
    pub builder: crate::shell::connector::State,
    /// The tool card this frame ([`crate::shell::tool_card`]).
    pub card: crate::shell::tool_card::Now,
    /// How far the strip is scrolled (a window too short for it), and its content's height last
    /// frame.
    pub scroll: f32,
    content: f32,
}

impl App {
    /// Whether the open page is a panel layout page, whose strip has the panel groups.
    pub fn on_panel_page(&mut self) -> bool {
        let (Some(p), Some(page)) = (self.project.clone(), self.panel.active) else { return false };
        p.read(&mut self.cad.session, |p, _| {
            matches!(p.ledger.document().pages().get(&page).map(|x| &x.kind), Some(ecad_model::PageKind::PanelLayout { .. }))
        })
        .unwrap_or(false)
    }

    /// Start a tool (an action with a group): its command, with nothing picked yet.
    pub fn start_tool(&mut self, a: &'static Action) {
        use crate::commands::actions::Params;
        // One that starts a tool or takes the selection itself needs no object named.
        let own = matches!(a.params, Params::Start | Params::StartWith(_) | Params::Selected);
        let target = if own { None } else { self.target_from_selection() };
        // Nothing selected, or no wire where one is numbered: a tool that acts on an object asks for it.
        let given = target.as_ref().is_some_and(|t| a.command != "wirenumber" || t.conductor.is_some());
        let r = if matches!(a.params, Params::StartAt) && !given && self.writable() {
            self.shell.tools.intent.refusal = None;
            self.cad.session.cancel();
            self.start_command(a.command)
        } else {
            self.run_action(a, target.as_ref(), None)
        };
        if let Err(e) = r {
            self.refuse(crate::text::label(a.label), e.to_string(), target.as_ref());
        }
    }

    /// Whether the running command is the tool group `gi`'s key last started.
    pub fn group_tool_running(&self, gi: usize) -> bool {
        if self.shell.tools.stepping != Some(gi) {
            return false;
        }
        self.group_running(gi)
    }

    /// The one group lit for the running tool: the group whose last-used tool it is, else the
    /// first group that lists it (Bridge is in Terminal and Wire; only one lights).
    pub fn lit_group(&self) -> Option<usize> {
        (0..GROUPS.len()).find(|gi| self.group_running(*gi)).or_else(|| GROUPS.iter().position(|g| self.group_has_running(&g.tools())))
    }

    /// Whether the running command is one of `tools` (a tool, not a window action).
    fn group_has_running(&self, tools: &[&'static Action]) -> bool {
        let Some(r) = self.cad.session.running.as_ref() else { return false };
        tools.iter().any(|a| a.is_tool() && !a.command.is_empty() && r.id.eq_ignore_ascii_case(a.command))
    }

    /// Whether the running command is group `gi`'s last-used tool.
    fn group_running(&self, gi: usize) -> bool {
        let last = self.shell.tools.last.get(gi).copied().unwrap_or(0);
        let tools = GROUPS.get(gi).map(Group::tools).unwrap_or_default();
        let command = tools.get(last).map(|a| a.command).filter(|c| !c.is_empty());
        command.is_some_and(|c| self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case(c)))
    }

    /// A group key (V D T W C), by the group's [`KeyStarts`]: its last-used tool, or the next one when the key was
    /// the last pressed and its tool still runs; or always its first tool, left running when it already is.
    pub fn group_key(&mut self, bind: &str) {
        let Some(gi) = GROUPS.iter().position(|g| g.bind == Some(bind)) else { return };
        let Some(g) = GROUPS.get(gi) else { return };
        let tools = g.tools();
        if tools.is_empty() {
            return;
        }
        let last = self.shell.tools.last.get(gi).copied().unwrap_or(0).min(tools.len() - 1);
        let next = match g.key_starts {
            KeyStarts::LastUsed => {
                let again = self.shell.tools.stepping == Some(gi) && self.cad.session.running.is_some();
                if again { (last + 1) % tools.len() } else { last }
            }
            KeyStarts::First => {
                if tools.first().is_some_and(|a| self.group_has_running(std::slice::from_ref(a))) {
                    return;
                }
                0
            }
        };
        if let Some(slot) = self.shell.tools.last.get_mut(gi) {
            *slot = next;
        }
        self.shell.tools.stepping = Some(gi);
        if let Some(a) = tools.get(next).copied() {
            self.start_tool(a);
        }
    }

    /// Open the navigation card for `tab`, or close it when it is open.
    pub fn toggle_panel(&mut self, tab: LeftTab) {
        self.toggle_card(crate::shell::cards::Card::of_left(tab));
    }
}

/// How a strip button is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    /// The tool in use: the accent.
    Current,
    /// An open panel or an open flyout.
    On,
    /// A toggle that is on: the soft accent, its icon and label in the accent text.
    Toggle,
}

/// One strip button at `r`: the icon over its label, a hover fill, and its accessible label.
fn button(ui: &mut egui::Ui, r: Rect, icon: Icon, text: &str, label: &str, look: Look, enabled: bool) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let resp = bar::hit(ui, r, label, matches!(look, Look::Current | Look::On), look == Look::Current, enabled);
    if look == Look::Toggle {
        ui.painter().rect_filled(r, ecad_widgets::style::corner(ecad_widgets::tokens::radius::TOOL), ecad_widgets::color(s.accent_soft));
    }
    let (icon_ink, text_ink) = match look {
        Look::Current => (ecad_widgets::color(ecad_widgets::tokens::WHITE), ecad_widgets::color(ecad_widgets::tokens::WHITE)),
        Look::On => (ecad_widgets::color(s.accent_text), ecad_widgets::color(s.text)),
        Look::Toggle => (ecad_widgets::color(s.accent_text), ecad_widgets::color(s.accent_text)),
        Look::Plain if !enabled => (ecad_widgets::color(s.text_3), ecad_widgets::color(s.text_3)),
        Look::Plain if resp.hovered() => (ecad_widgets::color(s.text), ecad_widgets::color(s.text)),
        Look::Plain => (ecad_widgets::color(s.text_2), ecad_widgets::color(s.text_2)),
    };
    let icon_rect = Rect::from_center_size(pos2(r.center().x, r.top() + 6.0 + size::TOOL_ICON / 2.0), vec2(size::TOOL_ICON, size::TOOL_ICON));
    ecad_widgets::icons::paint(ui.painter(), icon_rect, icon, icon_ink);
    ui.painter().text(pos2(r.center().x, r.bottom() - 9.0), egui::Align2::CENTER_CENTER, text, label_font(ui, text, r.width()), text_ink);
    resp
}

/// The font for a strip or rail button's label `text` in a button `width` wide: the label style, or a
/// smaller one when the label would not fit (the bar is narrower than [`bar_width`] asked for, as in
/// a window too small for it).
pub(crate) fn label_font(ui: &egui::Ui, text: &str, width: f32) -> egui::FontId {
    let room = width - 2.0 * MARK_ROOM;
    let small = TypeStyle { size: SMALLEST_LABEL, ..LABEL };
    let style = if bar::text_width(ui, text, LABEL) <= room { LABEL } else { small };
    bar::font(ui, style)
}

/// A flyout's corner mark: a small triangle in the button's bottom-right corner.
fn corner_mark(ui: &egui::Ui, r: Rect, look: Look) {
    let s = ecad_widgets::SHELL;
    let c = if look == Look::Current { ecad_widgets::color(ecad_widgets::tokens::WHITE) } else { ecad_widgets::color(s.text_3) };
    let (x, y) = (r.right() - 3.0, r.bottom() - 3.0);
    ui.painter().add(egui::Shape::convex_polygon(vec![pos2(x, y - 4.0), pos2(x, y), pos2(x - 4.0, y)], c, egui::Stroke::NONE));
}

/// A panel button's › (or ‹ while open) at its right edge, centred on the icon.
fn panel_mark(ui: &egui::Ui, r: Rect, open: bool) {
    let c = ecad_widgets::color(ecad_widgets::SHELL.text_3);
    let at = pos2(r.right() - 4.0, r.top() + 6.0 + size::TOOL_ICON / 2.0);
    let icon = if open { Icon::ChevronLeft } else { Icon::ChevronRight };
    ecad_widgets::icons::paint(ui.painter(), Rect::from_center_size(at, egui::Vec2::splat(ecad_widgets::tokens::space::M)), icon, c);
}

/// A divider across the strip at `y` (two hairlines for a double one).
fn divider(ui: &egui::Ui, rect: Rect, y: f32, double: bool) {
    let stroke = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong));
    let xs = (rect.left() + space::M)..=(rect.right() - space::M);
    ui.painter().hline(xs.clone(), y.round() + 0.5, stroke);
    if double {
        ui.painter().hline(xs, y.round() + 3.5, stroke);
    }
}

/// Draw the strip in `rect`.
pub fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    crate::shell::fill(ui, rect, s.panel);
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
    // A window too short for the strip: the wheel scrolls it.
    if ui.rect_contains_pointer(rect) {
        t.shell.tools.scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    t.shell.tools.scroll = t.shell.tools.scroll.clamp(0.0, (t.shell.tools.content - rect.height()).max(0.0));
    let top = rect.top() - t.shell.tools.scroll;
    let content = crate::shell::in_rect(ui, rect, "ecad.shell.toolstrip", |ui| buttons(t, ui, rect, top));
    t.shell.tools.content = content;
}

/// The strip's buttons, from `top` (above `rect` when scrolled), clipped to `rect`. Returns the
/// height they take.
fn buttons(t: &mut App, ui: &mut egui::Ui, rect: Rect, top: f32) -> f32 {
    let bw = button_width(rect.width());
    let x = rect.center().x - bw / 2.0;
    let at = |y: f32| Rect::from_min_size(pos2(x, y), vec2(bw, size::TOOL_BUTTON));
    let mut y = top + space::S;

    // The panels.
    let mut panel = None;
    for (tab, icon) in PANELS {
        let r = at(y);
        y += size::TOOL_BUTTON + GAP;
        let open = t.card_is_open(crate::shell::cards::Card::of_left(tab));
        let look = if open { Look::On } else { Look::Plain };
        if button(ui, r, icon, crate::text::label(tab.label()), &panel_label(tab), look, true).clicked() {
            panel = Some(tab);
        }
        panel_mark(ui, r, open);
    }
    y += space::S;
    divider(ui, rect, y, true);
    y += space::M + 2.0;

    // The tool groups.
    let mut start = None;
    let mut link = None;
    let mut hovered_any = false;
    let running = t.cad.session.running.is_some();
    let writable = t.writable();
    let lit = t.lit_group();
    let panel_page = t.on_panel_page();
    for (gi, g) in GROUPS.iter().enumerate().filter(|(_, g)| g.group.on_strip(panel_page)) {
        let tools = g.tools();
        let r = at(y);
        y += size::TOOL_BUTTON + GAP;
        let last = t.shell.tools.last.get(gi).copied().unwrap_or(0);
        let current = tools.get(last).or(tools.first()).copied();
        // Select is current while nothing runs; a group while one of its tools runs.
        let is_current = if g.group == ToolGroup::Select { !running } else { lit == Some(gi) };
        let look = if is_current {
            Look::Current
        } else if t.shell.tools.flyout == Some(gi) {
            Look::On
        } else {
            Look::Plain
        };
        // The flyout is the group's hover (it names the tools), so the button has no tooltip;
        // Select, which has no flyout, names itself.
        let mut resp = button(ui, r, g.icon, crate::text::label(g.group.name()), &g.shown_label(), look, !tools.is_empty());
        if g.group == ToolGroup::Select {
            resp = resp.on_hover_text(g.shown_label());
        }
        if g.group != ToolGroup::Select {
            corner_mark(ui, r, look);
        }
        if resp.clicked() {
            start = current.map(|a| (gi, last, a));
            t.shell.tools.flyout = None;
        }
        if resp.hovered() && !tools.is_empty() {
            t.shell.tools.flyout = Some(gi);
            hovered_any = true;
        }
        if t.shell.tools.flyout == Some(gi) {
            let (chosen, over) = flyout(ui, g, &tools, last, writable, r);
            hovered_any |= over;
            match chosen {
                Some(Chosen::Tool(i)) => start = tools.get(i).map(|a| (gi, i, *a)),
                Some(Chosen::Link) => link = g.group.link(),
                None => {}
            }
            if chosen.is_some() {
                t.shell.tools.flyout = None;
            }
        }
        if g.group.divider_after() {
            y += space::XS;
            divider(ui, rect, y, false);
            y += space::XS + 2.0;
        }
    }
    if !hovered_any {
        t.shell.tools.flyout = None;
    }

    // The toggles at the foot.
    // The toggles at the foot: a click flips the mode, hovering opens its popout.
    let settings = t.cad.session.drafting_settings();
    let view = t.toggle_view();
    let mut toggle = None;
    let mut popout_cmds = Vec::new();
    let mut over_popout = false;
    // At the foot, or after the groups when the window is too short for both.
    let toggles_h = TOGGLES.len() as f32 * (size::TOOL_BUTTON + GAP) - GAP;
    let mut y = (rect.bottom() - space::S - toggles_h).max(y + 2.0 * space::S);
    divider(ui, rect, y - space::S, false);
    for (ti, (label, icon, command)) in TOGGLES.into_iter().enumerate() {
        let r = at(y);
        y += size::TOOL_BUTTON + GAP;
        let on = crate::shell::toggles::is_on(&settings, view, command);
        let look = if on { Look::Toggle } else { Look::Plain };
        let resp = button(ui, r, icon, crate::text::label(label), crate::text::label(label), look, true);
        corner_mark(ui, r, look);
        if resp.clicked() {
            toggle = Some(command);
        }
        if resp.hovered() {
            t.shell.tools.popout = Some(ti);
        }
        if t.shell.tools.popout == Some(ti) {
            let (cmds, over) = crate::shell::toggles::popout(ui, command, &settings, view, t.length_unit(), r);
            popout_cmds = cmds;
            over_popout |= over;
        }
    }
    if !over_popout {
        t.shell.tools.popout = None;
    }

    if let Some(tab) = panel {
        t.toggle_panel(tab);
    }
    if let Some(c) = toggle {
        let changes = crate::shell::toggles::click(&settings, view, c);
        t.apply_toggles(changes);
    }
    t.apply_toggles(popout_cmds);
    if let Some((gi, i, a)) = start {
        // A tool becomes the group's last-used one; a window action or a placeholder does not.
        if a.is_tool()
            && let Some(slot) = t.shell.tools.last.get_mut(gi)
        {
            *slot = i;
        }
        t.shell.tools.stepping = None;
        t.start_tool(a);
    }
    if let Some(a) = link {
        t.start_tool(a);
    }
    y - GAP + space::S - top
}

/// A flyout's row height, and its narrowest width.
pub(crate) const FLYOUT_ROW: f32 = 28.0;
pub(crate) const FLYOUT_MIN_W: f32 = 248.0;

/// What a click in a flyout chose: one of its tools (by index), or its foot's link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    Tool(usize),
    Link,
}

/// A popover beside the strip (a flyout or a toggle's popout): its frame, at `x`, centred
/// on `button` and kept inside the window. `width` and `height` are its content's size.
pub(crate) fn popover<R>(ui: &mut egui::Ui, id: &str, button: Rect, size: egui::Vec2, add: impl FnOnce(&mut egui::Ui, Rect) -> R) -> (R, Rect) {
    let screen = ui.ctx().content_rect();
    // A ribbon button's popover opens under it; a strip button's beside it.
    let rect = if button.top() < screen.top() + size::TITLE_BAR + size::RIBBON {
        let left = button.left().min(screen.right() - size.x - space::XS).max(screen.left());
        Rect::from_min_size(pos2(left.round(), (button.bottom() + space::XS).round()), size)
    } else {
        let top = (button.center().y - size.y / 2.0)
            .clamp(screen.top() + size::TITLE_BAR + size::RIBBON + space::XS, (screen.bottom() - size.y - space::XS).max(screen.top()));
        Rect::from_min_size(pos2(button.right() + space::XS, top.round()), size)
    };
    let area =
        egui::Area::new(egui::Id::unique(("ecad.shell.popover", id))).order(egui::Order::Foreground).fixed_pos(rect.min).show(ui.ctx(), |ui| {
            let s = ecad_widgets::SHELL;
            let corner = ecad_widgets::style::corner(ecad_widgets::tokens::radius::POPOVER);
            ui.painter().add(ecad_widgets::style::shadow().as_shape(rect, corner));
            ui.painter().rect(
                rect,
                corner,
                ecad_widgets::color(s.panel),
                egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
                egui::StrokeKind::Inside,
            );
            let (_, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, id));
            add(ui, rect)
        });
    (area.inner, rect)
}

/// One flyout row at `r`: icon, label and key cap, lit when it is the group's last-used tool,
/// greyed when it cannot run (its hover says why).
fn flyout_row(ui: &mut egui::Ui, r: Rect, a: &Action, current: bool, greyed: Option<&str>) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let resp =
        ui.interact(r, egui::Id::unique(("ecad.shell.flyout.row", a.id)), if greyed.is_some() { egui::Sense::hover() } else { egui::Sense::click() });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, greyed.is_none(), current, crate::text::label(a.label)));
    let row = r.shrink2(vec2(space::XS, ecad_widgets::tokens::line::HAIRLINE_PX));
    if current {
        ui.painter().rect_filled(row, ecad_widgets::style::corner(ecad_widgets::tokens::radius::BUTTON), ecad_widgets::color(s.accent_soft));
    } else if resp.hovered() && greyed.is_none() {
        ui.painter().rect_filled(row, ecad_widgets::style::corner(ecad_widgets::tokens::radius::BUTTON), ecad_widgets::color(s.hover));
    }
    let ink = if greyed.is_some() { s.text_3 } else { s.text };
    let icon = Rect::from_center_size(
        pos2(r.left() + space::L + ecad_widgets::tokens::size::ICON / 2.0, r.center().y),
        egui::Vec2::splat(ecad_widgets::tokens::size::ICON),
    );
    ecad_widgets::icons::paint(ui.painter(), icon, a.icon, ecad_widgets::color(if greyed.is_some() { s.text_3 } else { s.text_2 }));
    ui.painter().text(
        pos2(icon.right() + space::L, r.center().y),
        egui::Align2::LEFT_CENTER,
        crate::text::label(a.label),
        bar::font(ui, ecad_widgets::tokens::ui_type::BODY),
        ecad_widgets::color(ink),
    );
    if let Some(k) = a.key.and_then(|k| crate::shell::keymap::first_words(k.bind_id())) {
        keycap_at(ui, pos2(r.right() - space::M, r.center().y), &k);
    }
    match greyed {
        Some(why) => resp.on_hover_text(why),
        None => resp,
    }
}

/// A key cap whose right edge is at `right`, centred on its y.
fn keycap_at(ui: &mut egui::Ui, right: egui::Pos2, keys: &str) {
    let w = bar::text_width(ui, keys, ecad_widgets::tokens::ui_type::CAPTION) + 2.0 * space::S;
    let r = Rect::from_min_size(pos2(right.x - w, right.y - KEYCAP_H / 2.0), vec2(w, KEYCAP_H));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| ecad_widgets::prim::keycap(ui, keys));
}

/// The flyout of `g` beside its button: a header with the
/// group's name and key, a row per item (icon, label, key cap; greyed placeholders in place) and,
/// for some groups, a note with a link at its foot. Returns what was clicked, and whether the
/// pointer is over the flyout or its button.
fn flyout(ui: &mut egui::Ui, g: &Group, tools: &[&'static Action], last: usize, writable: bool, button: Rect) -> (Option<Chosen>, bool) {
    let label = flyout_label(g);
    let s = ecad_widgets::SHELL;
    let note = g.group.note().map(crate::text::label);
    let link = g.group.link();
    let body = ecad_widgets::tokens::ui_type::BODY;
    let widest = tools.iter().map(|a| bar::text_width(ui, crate::text::label(a.label), body)).fold(0.0, f32::max);
    let width = (widest + 2.0 * space::L + 16.0 + 64.0).max(if link.is_some() { 280.0 } else { FLYOUT_MIN_W }).round();
    let note_h = if note.is_some() { 64.0 } else { 0.0 };
    let height = FLYOUT_ROW + tools.len() as f32 * FLYOUT_ROW + space::S + note_h;
    let cx = actions::Context { target: None, writable };
    let (chosen, rect) = popover(ui, &label, button, vec2(width, height), |ui, rect| {
        let mut chosen = None;
        // Header: the group's name and its key.
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), FLYOUT_ROW));
        ui.painter().text(
            pos2(head.left() + space::L, head.center().y),
            egui::Align2::LEFT_CENTER,
            crate::text::label(g.group.name()),
            bar::font(ui, ecad_widgets::tokens::ui_type::SMALL),
            ecad_widgets::color(s.text_2),
        );
        if let Some(k) = g.bind.and_then(crate::shell::keymap::first_words) {
            keycap_at(ui, pos2(head.right() - space::M - space::XS, head.center().y), &k);
        }
        let mut y = head.bottom();
        for (i, a) in tools.iter().enumerate() {
            let r = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), FLYOUT_ROW));
            y += FLYOUT_ROW;
            let greyed = match (a.enabled)(&cx) {
                actions::Enabled::Greyed { why, .. } => Some(why),
                actions::Enabled::Ok => None,
            };
            if flyout_row(ui, r, a, i == last && greyed.is_none(), greyed.as_deref()).clicked() {
                chosen = Some(Chosen::Tool(i));
            }
        }
        // The foot: a note, and a link beside it.
        if let Some(n) = note {
            let top = y + space::S;
            ui.painter().hline(rect.x_range(), top.round() + 0.5, egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
            let link_w = link.map_or(0.0, |a| bar::text_width(ui, crate::text::label(a.label), body) + 2.0 * space::L + space::M);
            let text_rect =
                Rect::from_min_max(pos2(rect.left() + space::L, top + space::M), pos2(rect.right() - space::L - link_w, rect.bottom() - space::M));
            let galley = ui.painter().layout(
                n.to_string(),
                bar::font(ui, ecad_widgets::tokens::ui_type::SMALL),
                ecad_widgets::color(s.text_2),
                text_rect.width(),
            );
            ui.painter().galley(pos2(text_rect.left(), text_rect.center().y - galley.size().y / 2.0), galley, ecad_widgets::color(s.text_2));
            if let Some(a) = link {
                let r = Rect::from_min_size(
                    pos2(rect.right() - space::L - link_w + space::M, text_rect.center().y - 13.0),
                    vec2(link_w - space::M, LINK_H),
                );
                let ok = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                        ui.add(ecad_widgets::prim::Button::new(crate::text::label(a.label)).small())
                    })
                    .inner;
                if ok.clicked() {
                    chosen = Some(Chosen::Link);
                }
            }
        }
        chosen
    });
    let over = ui
        .ctx()
        .pointer_hover_pos()
        .is_some_and(|p| rect.expand(space::S).contains(p) || button.expand(space::S).contains(p) || gap(button, rect).contains(p));
    (chosen, over)
}

/// The space between a button and its popover, so the pointer can cross it.
fn gap(button: Rect, pop: Rect) -> Rect {
    Rect::from_min_max(pos2(button.right(), pop.top().min(button.top())), pos2(pop.left() + 1.0, pop.bottom().max(button.bottom())))
}
