//! Settings ▸ Keys: every key the shell reads, with its chords, and the buttons that change them
//! or give all of them their defaults again.
//!
//! The list is [`crate::shell::keymap::TABLE`], grouped; a person's change is kept as a program setting for this
//! computer (`keys.json` in the settings folder, which can also be edited by hand) and takes effect at once. A
//! fixed key (Esc, the interface size) is listed and has no buttons.

use ecad_text_macros::tr;
use ecad_widgets::prim::{Button, Kind, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::settings::card;
use crate::shell::keymap::{self, Chord, Entry, Group};
use crate::shell::state::Workspace;

/// The width of the words column: what the key does.
const NAME_W: f32 = 300.0;
/// The width of the key caps column.
const CAPS_W: f32 = 230.0;

/// Which binding is waiting for a key press, and whether the press is added to its chords.
#[derive(Debug, Clone, PartialEq)]
struct Capture {
    id: &'static str,
    add: bool,
}

fn capture_id() -> egui::Id {
    egui::Id::unique("ecad.settings.keys.capture")
}

fn said_id() -> egui::Id {
    egui::Id::unique("ecad.settings.keys.said")
}

/// The keys as they were before all were restored, until one is changed again.
fn before_id() -> egui::Id {
    egui::Id::unique("ecad.settings.keys.before")
}

/// The button that takes the restoring of every key back.
const TAKE_BACK: &str = "ecad.settings.keys.take-back";

/// Whether a key is being waited for (Esc then cancels it, and does not leave Settings).
pub(crate) fn capturing(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Option<Capture>>(capture_id())).flatten().is_some()
}

impl Entry {
    /// What the key does, in the language shown: a workspace's key is the workspace's name.
    pub fn name(&self) -> String {
        if let Some(i) = self.id.strip_prefix("workspace.").and_then(|n| n.parse::<usize>().ok()) {
            return Workspace::from_index(i.saturating_sub(1)).map(|w| w.label().to_string()).unwrap_or_default();
        }
        match self.id {
            "help" => tr!("shell.top_bar.help"),
            "agent_panel" => tr!("commands.actions.agent_panel"),
            "agent_control" => tr!("keys.name.agent_control"),
            "home" => tr!("shell.title_bar.home"),
            "new_project" => tr!("shell.top_bar.new_project"),
            "open_project" => tr!("shell.top_bar.open_project"),
            "save_as" => tr!("history.panel.save_as"),
            "print" => tr!("title_blocks.inspector.print"),
            "settings" => tr!("publish.settings"),
            "search" => tr!("shell.ribbon.search_commands"),
            "commands_panel" => tr!("settings.later.commands_panel"),
            "panels_left" => tr!("keys.name.panels_left"),
            "panels_right" => tr!("keys.name.panels_right"),
            "page_prev" => tr!("developer.debugger.previous_page"),
            "page_next" => tr!("developer.debugger.next_page"),
            "back" => tr!("library.search.back"),
            "forward" => tr!("keys.name.forward"),
            "fit" => tr!("settings.later.fit_the_sheet"),
            "zoom_selection" => tr!("shell.ribbon.zoom_to_selection"),
            "check.next" => tr!("keys.name.next_check"),
            "check.previous" => tr!("keys.name.previous_check"),
            "saving" => tr!("settings.later.how_your_work_is_kept"),
            "zoom_ui" => tr!("settings.later.interface_larger_or_smaller"),
            "escape" => tr!("settings.later.cancel_or_leave_settings"),
            "tool.select" => tr!("commands.actions.select"),
            "tool.draw" => tr!("commands.actions.draw"),
            "tool.text" => tr!("commands.actions.text"),
            "tool.wire" => tr!("cables.list.wire"),
            "tool.cable" => tr!("cables.list.cable"),
            "action.rotate" => tr!("commands.actions.rotate"),
            "action.mirror" => tr!("commands.actions.mirror"),
            "action.edit_tag" => tr!("settings.later.edit_the_selected_device_s_tag"),
            "action.delete" => tr!("commands.actions.delete"),
            "action.copy" => tr!("commands.actions.copy"),
            "action.paste" => tr!("commands.actions.paste"),
            "action.duplicate" => tr!("commands.actions.duplicate"),
            "action.undo" => tr!("commands.actions.undo"),
            "action.redo" => tr!("commands.actions.redo"),
            "tool.device" => tr!("commands.actions.device"),
            "tool.terminal" => tr!("reports.panel.terminals"),
            "tool.bridge" => tr!("commands.actions.bridge"),
            "tool.continue" => tr!("commands.actions.add_reference"),
            "tool.location" => tr!("commands.actions.location_box"),
            "tool.rail" => tr!("commands.actions.rail"),
            "tool.trunking" => tr!("commands.actions.trunking"),
            "tool.cutout" => tr!("commands.actions.cut_out"),
            "tool.dimension" => tr!("commands.actions.dimension"),
            "measure.distance" => tr!("commands.actions.measure_distance"),
            "measure.area" => tr!("commands.actions.measure_area"),
            "edit.move" => tr!("commands.actions.move"),
            "edit.grab" => tr!("commands.actions.grab"),
            "edit.properties" => tr!("commands.actions.edit"),
            "text.find" => tr!("commands.actions.find_and_replace"),
            "page.new" => tr!("commands.actions.new_page"),
            "check.checks" => tr!("cables.list.checks"),
            "builder.select" => tr!("commands.actions.select"),
            "builder.draw" => tr!("commands.actions.draw"),
            "builder.modify" => tr!("shell.ribbon.modify"),
            "builder.text" => tr!("commands.actions.text"),
            "builder.point" => tr!("library.builder.connection_point"),
            "builder.slot" => tr!("library.builder.text_slot"),
            "builder.origin" => tr!("library.builder.origin"),
            "titleblock.select" => tr!("commands.actions.select"),
            "titleblock.line" => tr!("commands.actions.line"),
            "titleblock.text" => tr!("commands.actions.text"),
            "titleblock.field" => tr!("title_blocks.inspector.field"),
            "titleblock.logo" => tr!("title_blocks.canvas.logo"),
            "structure.add_under" => tr!("devices.structure.add_under_this"),
            "structure.add_beside" => tr!("devices.structure.add_beside_this"),
            "structure.move_up" => tr!("devices.structure.move_up_a_level"),
            "structure.move_under" => tr!("devices.structure.move_under_the_one_above"),
            _ => "",
        }
        .to_string()
    }
}

fn group_title(g: Group) -> &'static str {
    match g {
        Group::Window => tr!("settings.shortcuts.group_window"),
        Group::Workspaces => tr!("settings.shortcuts.group_workspaces"),
        Group::Tools => tr!("settings.shortcuts.group_tools"),
        Group::Edit => tr!("settings.shortcuts.group_edit"),
        Group::SymbolBuilder => tr!("settings.shortcuts.group_symbol_builder"),
        Group::TitleBlocks => tr!("settings.shortcuts.group_title_blocks"),
        Group::Structure => tr!("settings.shortcuts.group_structure"),
    }
}

/// Settings ▸ Keys. `go`: the key to turn to, its **Change** under the keyboard; taken once it is shown.
pub(crate) fn shortcuts(ui: &mut egui::Ui, go: &mut Option<&'static str>) {
    ui.set_max_width(ui.available_width().min(900.0));
    let ctx = ui.ctx().clone();
    let mut cap: Option<Capture> = ctx.data(|d| d.get_temp::<Option<Capture>>(capture_id())).flatten();
    let mut said: String = ctx.data(|d| d.get_temp::<String>(said_id())).unwrap_or_default();
    let mut before: Option<keymap::Keymap> = ctx.data(|d| d.get_temp::<Option<keymap::Keymap>>(before_id())).flatten();
    let settings = crate::shell::host::host().settings.clone();
    if let Some(c) = cap.clone() {
        match pressed(&ctx) {
            Pressed::Nothing => {}
            Pressed::Cancel => cap = None,
            Pressed::Chord(chord) => {
                let mut chords = if c.add { keymap::with(|k| k.chords(c.id)) } else { Vec::new() };
                if !chords.contains(&chord) {
                    chords.push(chord);
                }
                said = told(keymap::change(&settings, c.id, Some(chords)));
                before = None;
                cap = None;
            }
        }
    }
    let mut reset: Option<&'static str> = None;
    let mut start: Option<Capture> = None;
    let mut back = None;
    if let Some(was) = &before {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr!("settings.keys.restored")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
            let r = ui.add(Button::new(tr!("commands.actions.undo")).kind(Kind::Quiet).small());
            ecad_widgets::prim::author_id(&r, TAKE_BACK);
            if r.clicked() {
                back = Some(was.clone());
            }
        });
        ui.add_space(space::M);
    }
    card(
        ui,
        tr!("settings.later.keys"),
        |ui| {
            ui.label(egui::RichText::new(tr!("settings.shortcuts.where_kept")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
        },
        |ui| {
            let s = ecad_widgets::SHELL;
            // The groups under their names, one row each (the name is a row of its own): a long list turns in pages.
            let mut lines: Vec<Result<Group, &keymap::Entry>> = Vec::new();
            for g in Group::ALL {
                lines.push(Ok(g));
                lines.extend(keymap::TABLE.iter().filter(|e| e.group == g).map(Err));
            }
            // The pager counts rows with nothing between them.
            let spacing = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.y = 0.0;
            let jump = go.and_then(|id| lines.iter().position(|l| l.is_err_and(|e| e.id == id)));
            ecad_widgets::paging::list(
                ui,
                egui::Id::unique("settings.shortcuts.list"),
                lines.len(),
                ecad_widgets::tokens::size::ROW_TABLE,
                jump,
                |ui, row| {
                    let e = match lines.get(row) {
                        Some(Ok(g)) => {
                            ui.add_space(space::S);
                            ui.label(egui::RichText::new(group_title(*g)).strong().color(ecad_widgets::color(s.text_2)));
                            return;
                        }
                        Some(Err(e)) => *e,
                        None => return,
                    };
                    let found = *go == Some(e.id);
                    if found {
                        *go = None;
                    }
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(NAME_W, ecad_widgets::tokens::size::ROW_TABLE),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(NAME_W);
                                ui.add(egui::Label::new(egui::RichText::new(e.name()).color(ecad_widgets::color(s.text))).wrap());
                            },
                        );
                        let waiting = cap.as_ref().is_some_and(|c| c.id == e.id);
                        ui.allocate_ui_with_layout(
                            egui::vec2(CAPS_W, ecad_widgets::tokens::size::ROW_TABLE),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(CAPS_W);
                                if waiting {
                                    ui.label(egui::RichText::new(tr!("settings.shortcuts.press_a_key")).color(ecad_widgets::color(s.accent_text)));
                                } else {
                                    let chords = keymap::with(|k| k.chords(e.id));
                                    if chords.is_empty() {
                                        ui.label(egui::RichText::new(tr!("cables.editor.none")).color(ecad_widgets::color(s.text_3)));
                                    }
                                    for c in &chords {
                                        ecad_widgets::prim::keycap(ui, &c.words());
                                    }
                                }
                            },
                        );
                        if !e.rebindable {
                            ecad_widgets::prim::pill(ui, tr!("devices.list.fixed"), Tone::Neutral);
                            return;
                        }
                        let change = ui.add(Button::new(tr!("shell.placing.change")).kind(Kind::Secondary).small());
                        ecad_widgets::prim::author_id(&change, &format!("ecad.settings.keys.change.{}", e.id));
                        if found {
                            change.request_focus();
                        }
                        if change.clicked() {
                            start = Some(Capture { id: e.id, add: false });
                        }
                        if ui.add(Button::new(tr!("plc.slot_editor.add")).kind(Kind::Quiet).small()).clicked() {
                            start = Some(Capture { id: e.id, add: true });
                        }
                        if keymap::with(|k| k.is_changed(e.id)) && ui.add(Button::new(tr!("inspector.reset")).kind(Kind::Quiet).small()).clicked() {
                            reset = Some(e.id);
                        }
                    });
                },
            );
            ui.spacing_mut().item_spacing = spacing;
            if !said.is_empty() {
                ui.add_space(space::S);
                ecad_widgets::prim::note(ui, &said, Tone::Warning);
            }
        },
    );
    if let Some(id) = reset {
        said = told(keymap::change(&settings, id, None));
        before = None;
    }
    if let Some(km) = back {
        before = None;
        said = told(keymap::replace(&settings, km));
        cap = None;
    }
    if start.is_some() {
        cap = start;
        said.clear();
    }
    ctx.data_mut(|d| {
        d.insert_temp(capture_id(), cap);
        d.insert_temp(said_id(), said);
        d.insert_temp(before_id(), before);
    });
}

/// Give every key its default, and keep the keys as they were for the page's Undo.
pub(crate) fn restore_all(ctx: &egui::Context) {
    let before = keymap::with(keymap::Keymap::clone);
    let said = told(keymap::replace(&crate::shell::host::host().settings, keymap::Keymap::default()));
    ctx.data_mut(|d| {
        d.insert_temp(capture_id(), None::<Capture>);
        d.insert_temp(said_id(), said);
        d.insert_temp(before_id(), Some(before));
    });
}

/// What a refused or unsaved change says, in the language shown (empty when it went through).
fn told(r: Result<(), keymap::KeyError>) -> String {
    match r {
        Ok(()) => String::new(),
        Err(keymap::KeyError::Taken { chord, by }) => {
            tr!("settings.shortcuts.taken", key = chord.words(), what = keymap::entry(by).map(Entry::name).unwrap_or_default()).to_string()
        }
        Err(other) => other.to_string(),
    }
}

enum Pressed {
    Nothing,
    Cancel,
    Chord(Chord),
}

/// The first key pressed this frame (taken from the input), as a chord; Esc alone cancels.
fn pressed(ctx: &egui::Context) -> Pressed {
    if crate::shell::keys::take_escape(ctx) {
        return Pressed::Cancel;
    }
    ctx.input_mut(|i| {
        let at = i.events.iter().position(|e| matches!(e, egui::Event::Key { pressed: true, repeat: false, .. }));
        let Some(egui::Event::Key { key, modifiers, .. }) = at.map(|a| i.events.remove(a)) else { return Pressed::Nothing };
        Pressed::Chord(Chord { command: modifiers.command, shift: modifiers.shift, alt: modifiers.alt, key })
    })
}
