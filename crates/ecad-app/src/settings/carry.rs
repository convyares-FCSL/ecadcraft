//! Your own settings in a file: Look, Drawing, Folders, Agent and Keys, saved from one computer and taken in on another. The card at
//! the foot of Settings ▸ Folders and copies.
//!
//! # The file
//! One JSON object: `format` ([`FORMAT`]) and a part for each group in it, named by its page's word. A setting has its plain name, a
//! folder is written whole (empty: ECAD's own), and a theme, a language and a key stand by their words.
//!
//! # Semantics
//! - Each group has a tick, for saving and for taking in. Folders and Agent are not ticked until the person does it: they hold paths of
//!   one computer, and what an agent may do.
//! - A file is read whole and every value in it checked before anything is taken in. A damaged one, one of a newer ECAD, or one with a
//!   value this ECAD does not have is refused, and nothing changes.
//! - Folders and Agent cannot be ticked while a folder in them is not on this computer; the card names the folder.
//! - Taking in Agent sets what an agent may do, its folders and the port. It never turns access on or off.
//!
//! Excluded, never in the file: the recent projects, the window's place, the views of projects, and any token.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ecad_engine::agent::access::Mode;
use ecad_engine::agent::folders::{Folders, MOST};
use ecad_engine::simulation::CALCULATED_IN_MS;
use ecad_store::disk;
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Button, Checkbox, Kind, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::languages::Language;
use crate::settings::{Section, card};
use crate::shell::app::App;
use crate::shell::keymap::{self, Keymap};
use crate::shell::pick::PickFor;
use crate::shell::state::LongLists;
use crate::shell::theme::Choice;
use crate::shell::tool_card::Spot;

/// The file's format and its version.
pub const FORMAT: &str = "ecad-own-settings/1";
/// What [`FORMAT`] starts with in every version.
const FAMILY: &str = "ecad-own-settings/";
/// The name offered for the file.
pub(crate) const FILE_NAME: &str = "ecad-settings.json";
/// No file of these settings is larger.
const MOST_BYTES: u64 = 256 * 1024;
/// The ports an agent can be listened for on.
const PORTS: std::ops::RangeInclusive<u16> = 1024..=u16::MAX;

/// Stable ids: the buttons, and a group's tick (followed by `.` and [`Group::word`]).
pub const SAVE: &str = "ecad.settings.own.save";
pub const OPEN: &str = "ecad.settings.own.open";
pub const TAKE_IN: &str = "ecad.settings.own.take-in";
pub const CANCEL: &str = "ecad.settings.own.cancel";
pub const TICK: &str = "ecad.settings.own.tick";

/// Why a file of settings could not be used, in words for the person.
#[derive(Debug, thiserror::Error)]
pub enum OwnFileError {
    #[error("{}", tr!("settings.own.damaged"))]
    Damaged,
    #[error("{}", tr!("settings.own.newer"))]
    Newer,
    #[error("{}", tr!("settings.own.other_file"))]
    OtherFile,
    #[error("{}", tr!("settings.own.wrong_value", value = .0.clone()))]
    Value(String),
    #[error("{}", tr!("settings.own.cannot_read", path = .path.clone(), why = .why.to_string()))]
    Read { path: String, why: std::io::Error },
    #[error("{}", tr!("settings.own.cannot_write", path = .path.clone(), why = .why.to_string()))]
    Write { path: String, why: std::io::Error },
    #[error(transparent)]
    Path(#[from] ecad_file::binding::PathError),
    /// Taken in, but not kept for the next start.
    #[error("{}", tr!("settings.own.not_kept", why = .0.clone()))]
    NotKept(String),
}

/// The settings of one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Look,
    Drawing,
    Folders,
    Agent,
    Keys,
}

impl Group {
    /// In the order of the pages.
    pub const ALL: [Group; 5] = [Group::Look, Group::Drawing, Group::Folders, Group::Agent, Group::Keys];

    /// Its name in the file.
    pub fn word(self) -> &'static str {
        match self {
            Group::Look => "look",
            Group::Drawing => "drawing",
            Group::Folders => "folders",
            Group::Agent => "agent",
            Group::Keys => "keys",
        }
    }

    /// Its page.
    fn section(self) -> Section {
        match self {
            Group::Look => Section::Look,
            Group::Drawing => Section::Drawing,
            Group::Folders => Section::Folders,
            Group::Agent => Section::Agent,
            Group::Keys => Section::Keys,
        }
    }

    fn index(self) -> usize {
        Group::ALL.iter().position(|g| *g == self).unwrap_or(0)
    }

    /// Whether it is ticked before the person ticks anything.
    fn ticked_at_first(self) -> bool {
        !matches!(self, Group::Folders | Group::Agent)
    }
}

/// Which groups are ticked, in the order of [`Group::ALL`].
pub type Ticks = [bool; Group::ALL.len()];

/// The ticks before the person ticks anything.
fn first_ticks() -> Ticks {
    Group::ALL.map(Group::ticked_at_first)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    language: String,
    theme: String,
    light_theme: String,
    dark_theme: String,
    long_lists: LongLists,
    auto_collapse: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Drawing {
    join_in_line: bool,
    join_in_line_mm: f64,
    ask_cable: bool,
    points_shown: bool,
    tool_card: Spot,
    grid: bool,
    grid_lines: bool,
    calculation_step_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Places {
    new_projects: String,
    daily_copies: String,
    days_kept: u16,
    link_3d: String,
}

/// What an agent may do: the two choices of the Agent page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum May {
    ReadOnly,
    ChangeTheDrawing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Agent {
    may: May,
    /// The folders it may use; none given: the project that is open.
    only_folders: Option<Vec<String>>,
    port: u16,
}

/// The settings in a file, every value of it checked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnSettings {
    format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    look: Option<Look>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drawing: Option<Drawing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folders: Option<Places>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    agent: Option<Agent>,
    /// The keys the person changed, by what they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keys: Option<BTreeMap<String, Vec<String>>>,
}

impl OwnSettings {
    /// The settings in `text`.
    ///
    /// # Errors
    /// Why the file cannot be taken in, in words for the person.
    pub fn from_text(text: &str) -> Result<OwnSettings, OwnFileError> {
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| OwnFileError::Damaged)?;
        match v.get("format").and_then(Value::as_str) {
            Some(FORMAT) => {}
            Some(other) if other.strip_prefix(FAMILY).is_some_and(|n| n.parse::<u32>().is_ok_and(|n| n > 1)) => {
                return Err(OwnFileError::Newer);
            }
            _ => return Err(OwnFileError::OtherFile),
        }
        let read: OwnSettings = serde_json::from_value(v).map_err(|_| OwnFileError::Damaged)?;
        match read.wrong_value() {
            Some(value) => Err(OwnFileError::Value(value)),
            None => Ok(read),
        }
    }

    /// The first value ECAD does not have, or that is out of its range.
    fn wrong_value(&self) -> Option<String> {
        if let Some(l) = &self.look {
            if Language::parse(&l.language).is_none() {
                return Some(l.language.clone());
            }
            if Choice::parse(&l.theme).is_none() {
                return Some(l.theme.clone());
            }
            if let Some(t) = [&l.light_theme, &l.dark_theme].into_iter().find(|t| ecad_widgets::Theme::named(t).is_none()) {
                return Some(t.clone());
            }
        }
        if let Some(mm) = self.drawing.as_ref().map(|d| d.join_in_line_mm).filter(|mm| !ecad_electrical::wires::facing::RANGE_MM.contains(mm)) {
            return Some(format!("join_in_line_mm {mm}"));
        }
        if self.folders.as_ref().is_some_and(|f| f.days_kept == 0) {
            return Some("days_kept 0".into());
        }
        if let Some(a) = &self.agent {
            if !PORTS.contains(&a.port) {
                return Some(a.port.to_string());
            }
            if a.only_folders.as_ref().is_some_and(|f| f.len() > MOST) {
                return Some("only_folders".into());
            }
        }
        match self.keymap() {
            Err(OwnFileError::Value(said)) => Some(said),
            _ => None,
        }
    }

    /// The keys in it; the error says what is wrong with them.
    fn keymap(&self) -> Result<Option<Keymap>, OwnFileError> {
        let Some(keys) = &self.keys else { return Ok(None) };
        let (km, said) = Keymap::from_text(&json!({"format": keymap::FORMAT, "keys": keys}).to_string());
        if said.is_empty() { Ok(Some(km)) } else { Err(OwnFileError::Value(said.join(" "))) }
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        format!("{}\n", serde_json::to_string_pretty(self).unwrap_or_default())
    }

    /// Whether `group` is in it.
    pub fn has(&self, group: Group) -> bool {
        match group {
            Group::Look => self.look.is_some(),
            Group::Drawing => self.drawing.is_some(),
            Group::Folders => self.folders.is_some(),
            Group::Agent => self.agent.is_some(),
            Group::Keys => self.keys.is_some(),
        }
    }

    /// The first folder of `group` that is not on this computer.
    fn missing(&self, group: Group) -> Option<String> {
        let folders: Vec<&String> = match group {
            Group::Folders => self.folders.iter().flat_map(|f| [&f.new_projects, &f.daily_copies, &f.link_3d]).filter(|f| !f.is_empty()).collect(),
            Group::Agent => self.agent.iter().filter_map(|a| a.only_folders.as_ref()).flatten().collect(),
            _ => Vec::new(),
        };
        folders.into_iter().find(|f| !Path::new(f).is_absolute() || !disk::is_folder(Path::new(f))).cloned()
    }
}

/// What the card keeps while Settings is open.
#[derive(Debug)]
pub struct OwnFile {
    ticks: Ticks,
    /// The file chosen, read, waiting for its ticks.
    pub(crate) read: Option<(String, OwnSettings)>,
    said: Option<(Tone, String)>,
}

impl Default for OwnFile {
    fn default() -> Self {
        OwnFile { ticks: first_ticks(), read: None, said: None }
    }
}

impl App {
    /// This computer's settings of the groups ticked.
    pub fn own_settings(&self, ticks: Ticks) -> OwnSettings {
        let s = &self.shell.state;
        let wanted = |g: Group| ticks.get(g.index()).copied().unwrap_or(false);
        let whole = |folder: &str| match folder.trim() {
            "" => String::new(),
            f => self.resolve(f).map_or_else(|_| f.to_string(), |p| p.display().to_string()),
        };
        let agent = || {
            let only_folders = match self.agent.folders() {
                Folders::OpenProject => None,
                Folders::Only(list) => Some(list.iter().map(|f| f.display().to_string()).collect()),
            };
            let may = if self.agent.last_on == Mode::Write { May::ChangeTheDrawing } else { May::ReadOnly };
            Agent { may, only_folders, port: self.agent.pref.port }
        };
        OwnSettings {
            format: FORMAT.into(),
            look: wanted(Group::Look).then(|| Look {
                language: s.language.code().into(),
                theme: s.theme.word().into(),
                light_theme: s.light_theme.word().into(),
                dark_theme: s.dark_theme.word().into(),
                long_lists: s.long_lists,
                auto_collapse: s.card_open.auto_collapse,
            }),
            drawing: wanted(Group::Drawing).then_some(Drawing {
                join_in_line: s.join_in_line,
                join_in_line_mm: s.join_in_line_mm,
                ask_cable: s.ask_cable,
                points_shown: s.points_shown,
                tool_card: s.tool_card.spot,
                grid: s.grid,
                grid_lines: s.grid_lines,
                calculation_step_ms: s.calculated_in_ms,
            }),
            folders: wanted(Group::Folders).then(|| Places {
                new_projects: whole(&s.projects_folder),
                daily_copies: whole(&s.copies_folder),
                days_kept: s.copies_kept,
                link_3d: whole(&s.link_folder),
            }),
            agent: wanted(Group::Agent).then(agent),
            keys: wanted(Group::Keys).then(|| keymap::with(Keymap::changed_words)),
        }
    }

    /// Take in the groups of `from` that are ticked, in it, and usable on this computer.
    ///
    /// # Errors
    /// Some of it could not be kept for the next start, or its keys are none; in words.
    pub fn take_in_settings(&mut self, from: &OwnSettings, ticks: Ticks) -> Result<(), OwnFileError> {
        let wanted = |g: Group| ticks.get(g.index()).copied().unwrap_or(false) && from.missing(g).is_none();
        let keys = from.keymap()?;
        let s = &mut self.shell.state;
        if let Some(l) = from.look.as_ref().filter(|_| wanted(Group::Look)) {
            s.language = Language::parse(&l.language).unwrap_or(s.language);
            s.theme = Choice::parse(&l.theme).unwrap_or(s.theme);
            s.light_theme = ecad_widgets::Theme::named(&l.light_theme).unwrap_or(s.light_theme);
            s.dark_theme = ecad_widgets::Theme::named(&l.dark_theme).unwrap_or(s.dark_theme);
            s.long_lists = l.long_lists;
            s.card_open.auto_collapse = l.auto_collapse;
        }
        if let Some(d) = from.drawing.as_ref().filter(|_| wanted(Group::Drawing)) {
            (s.join_in_line, s.join_in_line_mm, s.ask_cable) = (d.join_in_line, d.join_in_line_mm, d.ask_cable);
            (s.points_shown, s.tool_card.spot, s.grid, s.grid_lines) = (d.points_shown, d.tool_card, d.grid, d.grid_lines);
            s.calculated_in_ms = CALCULATED_IN_MS.into_iter().find(|ms| *ms == d.calculation_step_ms).unwrap_or(s.calculated_in_ms);
        }
        if let Some(f) = from.folders.as_ref().filter(|_| wanted(Group::Folders)) {
            (s.projects_folder, s.copies_folder, s.copies_kept) = (f.new_projects.clone(), f.daily_copies.clone(), f.days_kept);
            s.link_folder.clone_from(&f.link_3d);
            self.use_link_folder();
        }
        self.sync_language();
        let mut not_kept = Vec::new();
        if let Some(a) = from.agent.as_ref().filter(|_| wanted(Group::Agent)) {
            let folders = a.only_folders.as_ref().map_or(Folders::OpenProject, |f| Folders::Only(f.iter().map(PathBuf::from).collect()));
            self.agent.set_folders(folders);
            not_kept.extend(self.agent.folders_said.clone());
            let mode = if a.may == May::ChangeTheDrawing { Mode::Write } else { Mode::Read };
            if self.agent.pref.mode == Mode::Off {
                self.agent.last_on = mode;
            } else if self.agent.pref.mode != mode {
                self.agent_set_mode(mode);
            }
            if a.port != self.agent.pref.port {
                self.agent.port_text = a.port.to_string();
                self.agent_run_port();
            }
        }
        if let Some(km) = keys.filter(|_| wanted(Group::Keys)) {
            not_kept.extend(keymap::replace(&crate::shell::host::host().settings, km).err().map(|e| e.to_string()));
        }
        if not_kept.is_empty() { Ok(()) } else { Err(OwnFileError::NotKept(not_kept.join(" "))) }
    }
}

impl App {
    /// Write the groups ticked on the card to the file at `path`. With `replace` off a file that is there is never replaced.
    ///
    /// # Errors
    /// The file could not be written, in words.
    pub(crate) fn save_own_settings(&mut self, path: &str, replace: bool) -> Result<(), OwnFileError> {
        let path = self.resolve(path)?;
        let text = self.own_settings(self.settings.own.ticks).to_text();
        let done = if replace { disk::write_replacing(&path, text.as_bytes()) } else { disk::write_new_file(&path, text.as_bytes()) };
        let name = path.display().to_string();
        done.map_err(|why| OwnFileError::Write { path: name.clone(), why })?;
        self.settings.own.said = Some((Tone::Neutral, tr!("settings.own.saved", path = name)));
        Ok(())
    }

    /// Read the file at `path`: the card then asks what of it to take in.
    ///
    /// # Errors
    /// The file could not be read, or not used whole, in words.
    pub(crate) fn read_own_settings(&mut self, path: &str) -> Result<(), OwnFileError> {
        let path = self.resolve(path)?;
        let name = path.display().to_string();
        let bytes = disk::read_all(&path, MOST_BYTES).map_err(|why| OwnFileError::Read { path: name.clone(), why })?;
        let file = OwnSettings::from_text(&String::from_utf8(bytes).map_err(|_| OwnFileError::Damaged)?)?;
        self.settings.own = OwnFile { read: Some((name, file)), ..OwnFile::default() };
        Ok(())
    }

    /// Say on the card why the file chosen could not be used.
    pub(crate) fn own_settings_done(&mut self, done: Result<(), OwnFileError>) {
        if let Err(why) = done {
            self.settings.own.said = Some((Tone::Error, why.to_string()));
        }
    }
}

/// The ticks: every group, or those of `file`.
fn ticks(ui: &mut egui::Ui, ticks: &mut Ticks, file: Option<&OwnSettings>) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (group, on) in Group::ALL.into_iter().zip(ticks.iter_mut()) {
            if file.is_some_and(|f| !f.has(group)) {
                *on = false;
                continue;
            }
            let missing = file.and_then(|f| f.missing(group));
            *on &= missing.is_none();
            let r = ui.add_enabled_ui(missing.is_none(), |ui| Checkbox::new(on, group.section().label()).show(ui)).inner;
            prim::author_id(&r, &format!("{TICK}.{}", group.word()));
            if let Some(folder) = missing {
                prim::note(ui, &tr!("settings.own.folder_missing", folder = folder), Tone::Warning);
            }
        }
    });
}

/// Draw the card.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    let mut own = std::mem::take(&mut t.settings.own);
    let mut asked = None;
    card(
        ui,
        tr!("settings.own.title"),
        |_| {},
        |ui| {
            ui.spacing_mut().item_spacing.y = space::S;
            if let Some((name, file)) = own.read.take() {
                prim::body(ui, &tr!("settings.own.from", path = name.clone()), true);
                ticks(ui, &mut own.ticks, Some(&file));
                let any = own.ticks.contains(&true);
                let (mut take, mut cancel) = (false, false);
                ui.horizontal(|ui| {
                    let b = Button::new(tr!("settings.own.take_in")).kind(Kind::Primary).small();
                    let r = ui.add(if any { b } else { b.disabled(tr!("settings.own.tick_one")) });
                    prim::author_id(&r, TAKE_IN);
                    take = r.clicked();
                    let r = ui.add(Button::new(tr!("settings.own.cancel")).small());
                    prim::author_id(&r, CANCEL);
                    cancel = r.clicked();
                });
                if take {
                    own.said = Some(match t.take_in_settings(&file, own.ticks) {
                        Ok(()) => (Tone::Neutral, tr!("settings.own.taken_in").to_string()),
                        Err(why) => (Tone::Error, why.to_string()),
                    });
                }
                if take || cancel {
                    own.ticks = first_ticks();
                } else {
                    own.read = Some((name, file));
                }
            } else {
                asked = choose(ui, &mut own);
            }
            if let Some((tone, words)) = &own.said {
                prim::note(ui, words, *tone);
            }
        },
    );
    t.settings.own = own;
    if let Some(what) = asked {
        t.choose_file(what);
    }
}

/// No file is chosen: what to save, and the two buttons. Each asks for its file at once.
fn choose(ui: &mut egui::Ui, own: &mut OwnFile) -> Option<PickFor> {
    prim::body(ui, tr!("settings.own.what"), true);
    ticks(ui, &mut own.ticks, None);
    let mut asked = None;
    ui.horizontal(|ui| {
        let b = Button::new(tr!("settings.own.save")).small();
        let r = ui.add(if own.ticks.contains(&true) { b } else { b.disabled(tr!("settings.own.tick_one")) });
        prim::author_id(&r, SAVE);
        if r.clicked() {
            asked = Some(PickFor::SaveOwnSettings);
        }
        let r = ui.add(Button::new(tr!("settings.own.open")).small());
        prim::author_id(&r, OPEN);
        if r.clicked() {
            asked = Some(PickFor::OpenOwnSettings);
        }
    });
    asked
}
