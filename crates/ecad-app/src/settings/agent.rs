//! Settings ▸ Agent: whether an agent may connect, what it may do, which folders it may use and what agents did lately. For this
//! computer.
//!
//! - **Agent access**: the switch, with what listens and who is connected under it, and a link to the Agent panel.
//! - **What it may do**: Read only and Change the drawing as choice cards.
//! - **Folders it may use**: the project that is open, or only what lies in the folders listed. This page is the one place that sets
//!   them: no command does, so no agent can ([`ecad_engine::agent::folders`] holds them).
//! - **Lately**: a row for each time an agent worked on a project ([`ecad_engine::agent::lately`]), in pages.
//! - **More**, folded: the port (applied on Enter or focus loss; a new port is used at the next start while the listener runs), and
//!   **Remember this choice** (off by default, and off again whenever the file holds Off: the mode holds for this run and ECAD starts
//!   with Off next time).
//!
//! The switch, the port and the cards are [`crate::agent::controls`]'s, the Agent panel's own, and work in every state. Under
//! `--control` a change holds for this run, and Remember this choice is disabled with the reason. The folders are kept in every case.

use std::path::PathBuf;

use ecad_engine::agent::folders::{Folders, MOST};
use ecad_engine::agent::lately::{KEPT, Visit};
use ecad_text_macros::tr;
use ecad_widgets::paging;
use ecad_widgets::prim::{self, Button, Kind, Segmented, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, vec2};

use crate::agent::controls;
use crate::settings::page::{framed, hairline, opener};
use crate::shell::app::App;
use crate::shell::pick::{self, PathSpec, ask_path, path_field};

/// The Remember toggle's visible words and accessible name.
pub const AGENT_REMEMBER: &str = "Remember this choice";
/// Remember's reason under `--control`.
pub const AGENT_REMEMBER_THIS_RUN: &str = "Set by --control for this run";
/// Stable ids: the choice between the open project and a list, the list's **Folder** button and its path, a folder's **Remove**
/// (followed by `.` and its place in the list), and More.
pub const WHICH_FOLDERS: &str = "ecad.settings.agent.folders";
pub const ADD_FOLDER: &str = "ecad.settings.agent.add-folder";
pub const FOLDER_PATH: &str = "ecad.settings.agent.folder";
pub const REMOVE_FOLDER: &str = "ecad.settings.agent.remove-folder";
pub const MORE: &str = "ecad.settings.agent.more";

const FOLDER: PathSpec = PathSpec::folder("ecad.agent");
/// The widest the page grows, and the columns of Lately.
const MAX_W: f32 = 900.0;
const LATELY_W: [f32; 4] = [140.0, 95.0, 160.0, 125.0];
/// The height of a row of Lately, and the fewest a page of it has.
const LATELY_H: f32 = 26.0;
const LATELY_LEAST: usize = 5;
/// The room under Lately for the heading of More, and with More open.
const MORE_H: f32 = 56.0;
const MORE_OPEN_H: f32 = 130.0;

/// What the page keeps while it is open.
#[derive(Debug, Default)]
pub struct AgentPage {
    /// The pass it was last drawn in: what is on the disk is read when it opens.
    pass: u64,
    lately: Vec<Visit>,
    more: bool,
    /// The folder being typed, where no picker can be shown, and why the last one was not taken.
    typed: String,
    said: Option<String>,
}

/// A part of the page: its name and what it is for at the left.
fn part(ui: &mut egui::Ui, name: &str, what: &str, add: impl FnOnce(&mut egui::Ui)) {
    framed(ui, name, what, add);
    ui.add_space(space::S);
    hairline(ui);
}

/// Draw the page.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    let mut page = std::mem::take(&mut t.settings.agent);
    let pass = ui.ctx().cumulative_pass_nr();
    if page.pass.saturating_add(1) < pass || page.pass == 0 {
        t.agent_look_at_folders();
        page.lately = t.agent.lately();
    }
    page.pass = pass;
    let foot = ui.clip_rect().bottom() - if page.more { MORE_OPEN_H } else { MORE_H };
    ui.scope(|ui| {
        ui.set_max_width(ui.available_width().min(MAX_W));
        part(ui, crate::text::label(controls::AGENT_SWITCH), tr!("settings.agent.access_what"), |ui| access(t, ui));
        part(ui, tr!("settings.agent.may_do"), tr!("settings.agent.may_do_what"), |ui| controls::mode_cards(t, ui, false));
        part(ui, tr!("settings.agent.folders"), tr!("settings.agent.folders_what"), |ui| folders(t, ui, &mut page));
        part(ui, tr!("settings.agent.lately"), &tr!("settings.agent.lately_what", n = KEPT.to_string()), |ui| lately(ui, &page.lately, foot));
        ui.add_space(space::S);
        if opener(ui, page.more, tr!("inspector.device.more"), MORE) {
            page.more = !page.more;
        }
        if page.more {
            more(t, ui);
        }
    });
    t.settings.agent = page;
}

/// The switch, what listens, and who is connected.
fn access(t: &mut App, ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = space::S;
    controls::switch(t, ui);
    let state = t.agent.state();
    ui.horizontal(|ui| {
        prim::mark(ui, state.mark(), state.color(), crate::text::label(state.mark().name()));
        prim::read_value(ui, &t.agent.status_text());
    });
    if t.agent.author_pending {
        prim::note(ui, crate::text::label(crate::agent::RESETTING_LOG), Tone::Warning);
    }
    let now = match t.agent.view.as_ref().filter(|v| v.live()) {
        Some(v) => tr!("settings.agent.agent_since_t", agent = v.agent.clone(), t = crate::agent::status::clock_short(v.since_ms)),
        None => tr!("settings.agent.no_agent_connected").to_string(),
    };
    prim::body(ui, &now, true);
    if ecad_widgets::control::link(ui, crate::text::label(controls::OPEN_PANEL)).clicked() {
        t.shell.settings_open = false;
        t.set_agent_panel(true);
    }
}

/// The folders an agent may use.
fn folders(t: &mut App, ui: &mut egui::Ui, page: &mut AgentPage) {
    ui.spacing_mut().item_spacing.y = space::S;
    let mut set: Option<Folders> = None;
    let now = t.agent.folders().clone();
    let mut at = usize::from(!now.open());
    let choices = [tr!("settings.agent.open_project"), tr!("settings.agent.only_these")];
    if Segmented::new(&mut at, &choices).name(WHICH_FOLDERS).show(ui).clicked.is_some() && (at == 1) == now.open() {
        set = Some(if at == 1 { Folders::nothing() } else { Folders::OpenProject });
        page.said = None;
    }
    if let Folders::Only(list) = &now {
        for (i, folder) in list.iter().enumerate() {
            let words = folder.display().to_string();
            ui.horizontal(|ui| {
                let remove = ui.add(Button::new(tr!("settings.agent.remove")).kind(Kind::Quiet).small());
                let name = tr!("settings.agent.remove_folder", folder = words.clone());
                remove.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                prim::author_id(&remove, &format!("{REMOVE_FOLDER}.{i}"));
                if remove.clicked() {
                    set = Some(Folders::Only(list.iter().filter(|f| *f != folder).cloned().collect()));
                }
                prim::body(ui, &words, false);
            });
            if !ecad_store::disk::is_folder(folder) {
                prim::note(ui, tr!("settings.agent.folder_gone"), Tone::Warning);
            }
        }
        if let Some(added) = add_folder(ui, page, list.len() < MOST) {
            match folder_at(t, &added) {
                Some(f) if list.contains(&f) => page.typed.clear(),
                Some(f) => {
                    set = Some(Folders::Only(list.iter().cloned().chain([f]).collect()));
                    page.typed.clear();
                    page.said = None;
                }
                None => page.said = Some(tr!("settings.agent.not_a_folder", folder = added)),
            }
        }
        if let Some(why) = &page.said {
            prim::note(ui, why, Tone::Error);
        }
        if list.is_empty() {
            prim::note(ui, tr!("settings.agent.no_folder"), Tone::Warning);
        } else if t.project_open() && t.agent.outside().is_some() {
            prim::note(ui, tr!("settings.agent.project_outside"), Tone::Warning);
        }
    } else {
        prim::note(ui, tr!("settings.agent.open_project_note"), Tone::Neutral);
    }
    if let Some(why) = &t.agent.folders_said {
        prim::note(ui, &tr!("settings.agent.folders_not_saved", why = why.clone()), Tone::Error);
    }
    if let Some(set) = set {
        t.agent.set_folders(set);
        t.agent_look_at_folders();
    }
}

/// **Folder**: the one chosen in the system's dialog, or typed where there is none.
fn add_folder(ui: &mut egui::Ui, page: &mut AgentPage, room: bool) -> Option<String> {
    let typed = pick::typed(ui.ctx());
    if typed {
        path_field(ui, &mut page.typed, FOLDER_PATH, FOLDER, None);
    }
    let b = Button::new(tr!("settings.agent.add_folder")).small();
    let r = ui.add(if room { b } else { b.disabled(tr!("settings.agent.no_more_folders")) });
    prim::author_id(&r, ADD_FOLDER);
    if r.clicked() {
        if typed {
            return Some(page.typed.clone()).filter(|p| !p.trim().is_empty());
        }
        ask_path(ui.ctx(), FOLDER_PATH, FOLDER, "");
    }
    if typed { None } else { pick::take_answer(ui.ctx(), FOLDER_PATH) }
}

/// The folder at `path`, given whole, if there is one.
fn folder_at(t: &App, path: &str) -> Option<PathBuf> {
    t.resolve(path.trim()).ok().filter(|f| f.is_absolute() && ecad_store::disk::is_folder(f))
}

/// What agents did lately: who, how much, on which project and when, in pages that end above `foot`.
fn lately(ui: &mut egui::Ui, visits: &[Visit], foot: f32) {
    if visits.is_empty() {
        prim::body(ui, tr!("settings.agent.nothing_lately"), true);
        return;
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let room = (foot - ui.cursor().top()).max(LATELY_LEAST as f32 * LATELY_H + size::ROW_TABLE);
    paging::uneven(ui, egui::Id::unique("ecad.settings.agent.lately"), &vec![LATELY_H; visits.len()], room, None, |ui, i| {
        let Some(v) = visits.get(i) else { return };
        let did = match v.changes {
            0 => tr!("settings.agent.only_read").to_string(),
            1 => tr!("settings.agent.one_change").to_string(),
            n => tr!("settings.agent.n_changes", n = n.to_string()),
        };
        let when = crate::shell::home::list::when_words(v.last_ms);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::L;
            for (words, width) in [&v.agent, &did, &v.project, &when].into_iter().zip(LATELY_W) {
                ui.allocate_ui_with_layout(vec2(width, LATELY_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_width(width);
                    ui.add(egui::Label::new(words.as_str()).truncate());
                });
            }
        });
    });
}

/// The port, and whether the choice is remembered.
fn more(t: &mut App, ui: &mut egui::Ui) {
    controls::port_field(t, ui);
    let locked = t.agent.this_run;
    let mut remember = t.agent.remember;
    let r = ecad_widgets::control::switch_row(ui, &mut remember, crate::text::label(AGENT_REMEMBER), !locked);
    if locked {
        r.on_disabled_hover_text(crate::text::label(AGENT_REMEMBER_THIS_RUN));
    }
    if remember != t.agent.remember {
        t.agent_set_remember(remember);
    }
}
