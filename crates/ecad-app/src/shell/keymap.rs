//! The keys: what each shortcut does, its default chords and the person's own.
//!
//! A **binding** is a stable id (`search`, `workspace.3`, `tool.wire`) with one or more **chords** (a key with
//! Ctrl, Shift and Alt as needed). [`TABLE`] lists every binding the shell reads, with its default chords; the
//! keys, the key caps in menus and Settings ▸ Keys all read it, so a key is named once. A person's changes
//! are kept as a program setting for this computer, in `keys.json` of the settings folder:
//!
//! ```json
//! {"format": "ecad-keys/1", "keys": {"search": ["Ctrl+Space", "F9"], "fit": []}}
//! ```
//!
//! Only the bindings that differ from the default are written; an empty list unbinds. The file can be edited by
//! hand: a chord that cannot be read, an unknown id or a chord two bindings share is ignored and said once.
//! Nothing here is stored in a project.
//!
//! The current keymap is held per thread (the window's thread draws and reads it): the key caps drawn in
//! tables that have no access to the app read it with [`words`].

use ecad_text_macros::tr;
use std::cell::RefCell;
use std::collections::BTreeMap;

use eframe::egui::Key;
use serde_json::{Value, json};

/// The settings file.
pub const FILE_NAME: &str = "keys.json";
/// The file's format.
pub const FORMAT: &str = "ecad-keys/1";
/// Largest file read.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// A key with the modifiers it needs. `command` is Ctrl (Cmd on macOS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

impl Chord {
    /// A chord from words: `Ctrl+Space`, `Alt+Left`, `F2`, `]` (any case; `Cmd` is Ctrl).
    pub fn parse(text: &str) -> Option<Chord> {
        let text = text.trim();
        // The key is the last part; a trailing `+` is the Plus key itself.
        let (mods, key) = match text.strip_suffix('+') {
            Some("") => ("", "+"),
            Some(head) => (head.strip_suffix('+').unwrap_or(head), "+"),
            None => text.rsplit_once('+').unwrap_or(("", text)),
        };
        let mut c = Chord { command: false, shift: false, alt: false, key: key_from_words(key.trim())? };
        for m in mods.split('+').map(str::trim).filter(|m| !m.is_empty()) {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "cmd" | "command" => c.command = true,
                "shift" => c.shift = true,
                "alt" => c.alt = true,
                _ => return None,
            }
        }
        Some(c)
    }

    /// The chord as key caps show it: `Ctrl+Shift+Z`.
    pub fn words(&self) -> String {
        let mut s = String::new();
        for (on, w) in [(self.command, MODIFIERS[0]), (self.shift, MODIFIERS[1]), (self.alt, MODIFIERS[2])] {
            if on {
                s.push_str(w);
                s.push('+');
            }
        }
        s.push_str(key_words(self.key));
        s
    }

    /// The letter a plain single-letter chord types (the key's name), so the key that acted is not also typed.
    pub fn typed_letter(&self) -> Option<char> {
        let w = key_words(self.key);
        let mut cs = w.chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) if !self.command && !self.alt => Some(c.to_ascii_lowercase()),
            _ => None,
        }
    }

    /// Whether `e` is this chord pressed (exact modifiers).
    fn is_event(&self, e: &eframe::egui::Event) -> bool {
        matches!(e, eframe::egui::Event::Key { key, pressed: true, modifiers, .. }
            if *key == self.key && modifiers.command == self.command && modifiers.shift == self.shift && modifiers.alt == self.alt)
    }
}

fn key_from_words(w: &str) -> Option<Key> {
    if let Some((k, _)) = KEY_NAMES.iter().find(|(_, name)| name.eq_ignore_ascii_case(w)) {
        return Some(*k);
    }
    match w.to_ascii_lowercase().as_str() {
        "del" => Some(Key::Delete),
        "pgup" => Some(Key::PageUp),
        "pgdn" => Some(Key::PageDown),
        _ => Key::from_name(w).or_else(|| {
            // `f2` as typed in a file.
            let mut up = w.to_string();
            if let Some(r) = up.get_mut(0..1) {
                r.make_ascii_uppercase();
            }
            Key::from_name(&up)
        }),
    }
}

/// The modifier words of a chord, as key caps and the file write them.
const MODIFIERS: [&str; 3] = ["Ctrl", "Shift", "Alt"];

/// Keys written by a word of ours rather than egui's name (the words of a key cap, not messages).
const KEY_NAMES: &[(Key, &str)] = &[
    (Key::Delete, "Del"),
    (Key::PageUp, "PgUp"),
    (Key::PageDown, "PgDn"),
    (Key::ArrowLeft, "\u{2190}"),
    (Key::ArrowRight, "\u{2192}"),
    (Key::ArrowUp, "\u{2191}"),
    (Key::ArrowDown, "\u{2193}"),
    (Key::Escape, "Esc"),
    (Key::Minus, "-"),
];

fn key_words(k: Key) -> &'static str {
    KEY_NAMES.iter().find(|(key, _)| *key == k).map_or_else(|| k.symbol_or_name(), |(_, w)| w)
}

/// Why a binding could not be changed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum KeyError {
    /// The binding is fixed or unknown.
    #[error("{0} cannot be changed")]
    Fixed(String),
    /// The key is another binding's (its id).
    #[error("{} is already {}", chord.words(), by)]
    Taken { chord: Chord, by: &'static str },
    /// The change holds for this run but the file could not be written.
    #[error(transparent)]
    Write(#[from] ecad_engine::ProjectError),
}

/// Where a binding is listed in Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Window,
    Workspaces,
    Tools,
    Edit,
    SymbolBuilder,
    TitleBlocks,
    Structure,
}

impl Group {
    pub const ALL: [Group; 7] =
        [Group::Window, Group::Workspaces, Group::Tools, Group::Edit, Group::SymbolBuilder, Group::TitleBlocks, Group::Structure];

    /// Whether its keys count only where a person works on one thing (a symbol, a title block, a list of locations), and come before
    /// a key that works everywhere there.
    fn in_one_place(self) -> bool {
        matches!(self, Group::SymbolBuilder | Group::TitleBlocks | Group::Structure)
    }
}

/// One binding: what it does and its default chords.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub id: &'static str,
    pub group: Group,
    pub defaults: &'static [&'static str],
    /// Whether the person can change it. A fixed key is listed and never rebound.
    pub rebindable: bool,
    /// Whether the key runs the ribbon button that carries its id (the keys the shell and the action table read
    /// themselves are not).
    pub ribbon: bool,
}

const fn e(id: &'static str, group: Group, defaults: &'static [&'static str]) -> Entry {
    Entry { id, group, defaults, rebindable: true, ribbon: false }
}

const fn r(id: &'static str, group: Group, defaults: &'static [&'static str]) -> Entry {
    Entry { id, group, defaults, rebindable: true, ribbon: true }
}

const fn fixed(id: &'static str, group: Group, defaults: &'static [&'static str]) -> Entry {
    Entry { id, group, defaults, rebindable: false, ribbon: false }
}

/// Every binding the shell reads.
pub const TABLE: &[Entry] = &[
    e("help", Group::Window, &["F1"]),
    e("agent_panel", Group::Window, &["F10"]),
    e("agent_control", Group::Window, &["F6"]),
    e("home", Group::Window, &["F12"]),
    e("new_project", Group::Window, &["Ctrl+N"]),
    e("open_project", Group::Window, &["Ctrl+O"]),
    e("print", Group::Window, &["Ctrl+P"]),
    e("settings", Group::Window, &["Ctrl+,"]),
    e("search", Group::Window, &["Ctrl+Space"]),
    e("commands_panel", Group::Window, &["Ctrl+/"]),
    e("panels_left", Group::Window, &["["]),
    e("panels_right", Group::Window, &["]"]),
    e("page_prev", Group::Window, &["PgUp"]),
    e("page_next", Group::Window, &["PgDn"]),
    e("back", Group::Window, &["Alt+Left"]),
    e("forward", Group::Window, &["Alt+Right"]),
    e("fit", Group::Window, &["F"]),
    e("zoom_selection", Group::Window, &["Shift+F"]),
    e("check.next", Group::Window, &["F4"]),
    e("check.previous", Group::Window, &["F3"]),
    fixed("saving", Group::Window, &["Ctrl+S"]),
    fixed("save_as", Group::Window, &["Ctrl+Shift+S"]),
    fixed("zoom_ui", Group::Window, &["Ctrl+=", "Ctrl+-", "Ctrl+Shift+0"]),
    fixed("escape", Group::Window, &["Esc"]),
    e("workspace.1", Group::Workspaces, &["Ctrl+1"]),
    e("workspace.2", Group::Workspaces, &["Ctrl+2"]),
    e("workspace.3", Group::Workspaces, &["Ctrl+3"]),
    e("workspace.4", Group::Workspaces, &["Ctrl+4"]),
    e("workspace.5", Group::Workspaces, &["Ctrl+5"]),
    e("workspace.6", Group::Workspaces, &["Ctrl+6"]),
    e("workspace.7", Group::Workspaces, &["Ctrl+7"]),
    e("workspace.8", Group::Workspaces, &["Ctrl+8"]),
    e("workspace.9", Group::Workspaces, &["Ctrl+9"]),
    e("workspace.10", Group::Workspaces, &["Ctrl+0"]),
    e("tool.select", Group::Tools, &["V"]),
    e("tool.draw", Group::Tools, &["D"]),
    e("tool.text", Group::Tools, &["T"]),
    e("tool.wire", Group::Tools, &["W"]),
    e("tool.cable", Group::Tools, &["C"]),
    r("tool.device", Group::Tools, &["A"]),
    r("tool.terminal", Group::Tools, &["N"]),
    r("tool.bridge", Group::Tools, &["B"]),
    r("tool.continue", Group::Tools, &["H"]),
    r("tool.location", Group::Tools, &["L"]),
    r("tool.rail", Group::Tools, &["I"]),
    r("tool.trunking", Group::Tools, &["U"]),
    r("tool.cutout", Group::Tools, &["O"]),
    r("tool.dimension", Group::Tools, &["J"]),
    e("measure.distance", Group::Tools, &["Q"]),
    e("measure.area", Group::Tools, &["Shift+Q"]),
    r("edit.move", Group::Edit, &["M"]),
    r("edit.grab", Group::Edit, &["G"]),
    r("edit.properties", Group::Edit, &["E"]),
    e("text.find", Group::Edit, &["Ctrl+F"]),
    r("page.new", Group::Window, &["S"]),
    e("check.checks", Group::Window, &["F8"]),
    e("action.rotate", Group::Edit, &["R"]),
    e("action.mirror", Group::Edit, &["X"]),
    e("action.edit_tag", Group::Edit, &["F2"]),
    e("action.delete", Group::Edit, &["Del"]),
    e("action.copy", Group::Edit, &["Ctrl+C"]),
    e("action.paste", Group::Edit, &["Ctrl+V"]),
    e("action.duplicate", Group::Edit, &["Ctrl+D"]),
    e("action.undo", Group::Edit, &["Ctrl+Z"]),
    e("action.redo", Group::Edit, &["Ctrl+Y", "Ctrl+Shift+Z"]),
    fixed("builder.select", Group::SymbolBuilder, &["V"]),
    fixed("builder.draw", Group::SymbolBuilder, &["D"]),
    fixed("builder.modify", Group::SymbolBuilder, &["M"]),
    fixed("builder.text", Group::SymbolBuilder, &["T"]),
    fixed("builder.point", Group::SymbolBuilder, &["C"]),
    fixed("builder.slot", Group::SymbolBuilder, &["S"]),
    fixed("builder.origin", Group::SymbolBuilder, &["O"]),
    fixed("titleblock.select", Group::TitleBlocks, &["V"]),
    fixed("titleblock.line", Group::TitleBlocks, &["L"]),
    fixed("titleblock.text", Group::TitleBlocks, &["T"]),
    fixed("titleblock.field", Group::TitleBlocks, &["D"]),
    fixed("titleblock.logo", Group::TitleBlocks, &["G"]),
    fixed("structure.add_under", Group::Structure, &["Insert"]),
    fixed("structure.add_beside", Group::Structure, &["Alt+Insert"]),
    fixed("structure.move_up", Group::Structure, &["Alt+Left"]),
    fixed("structure.move_under", Group::Structure, &["Alt+Right"]),
];

/// The entry with `id`.
pub fn entry(id: &str) -> Option<&'static Entry> {
    TABLE.iter().find(|x| x.id == id)
}

/// The default chords of `e`.
fn defaults(e: &Entry) -> Vec<Chord> {
    e.defaults.iter().filter_map(|w| Chord::parse(w)).collect()
}

/// The keymap: the person's chords for the bindings they changed; every other binding has its defaults.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keymap {
    changed: BTreeMap<String, Vec<Chord>>,
}

impl Keymap {
    /// The chords of binding `id`.
    pub fn chords(&self, id: &str) -> Vec<Chord> {
        match self.changed.get(id) {
            Some(c) => c.clone(),
            None => entry(id).map(defaults).unwrap_or_default(),
        }
    }

    /// Whether `id` has chords of the person's own.
    pub fn is_changed(&self, id: &str) -> bool {
        self.changed.contains_key(id)
    }

    /// The binding other than `id` that already has `chord`, if any.
    pub fn holder(&self, id: &str, chord: Chord) -> Option<&'static Entry> {
        TABLE.iter().find(|x| x.id != id && !x.group.in_one_place() && self.chords(x.id).contains(&chord))
    }

    /// Give `id` these chords (the defaults again when they are the defaults).
    ///
    /// # Errors
    /// The binding is fixed or unknown, or a chord is another binding's (named).
    pub fn set(&mut self, id: &str, chords: Vec<Chord>) -> Result<(), KeyError> {
        let Some(en) = entry(id).filter(|x| x.rebindable) else { return Err(KeyError::Fixed(id.to_string())) };
        for c in &chords {
            if let Some(other) = self.holder(id, *c) {
                return Err(KeyError::Taken { chord: *c, by: other.id });
            }
        }
        if chords == defaults(en) {
            self.changed.remove(id);
        } else {
            self.changed.insert(id.to_string(), chords);
        }
        Ok(())
    }

    /// `id` back to its defaults.
    ///
    /// # Errors
    /// The binding is fixed or unknown, or one of its defaults is another binding's by now (named).
    pub fn reset(&mut self, id: &str) -> Result<(), KeyError> {
        self.set(id, entry(id).map(defaults).unwrap_or_default())
    }

    /// Whether any binding has chords of the person's own.
    pub fn is_any_changed(&self) -> bool {
        !self.changed.is_empty()
    }

    /// The keymap a file's text holds, and what was left out of it, in words.
    pub fn from_text(text: &str) -> (Keymap, Vec<String>) {
        let mut km = Keymap::default();
        let mut said = Vec::new();
        let Ok(Value::Object(top)) = serde_json::from_str::<Value>(text) else {
            return (km, vec![tr!("keys.file.unreadable").to_string()]);
        };
        if top.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return (km, vec![tr!("keys.file.other_format").to_string()]);
        }
        let Some(Value::Object(keys)) = top.get("keys") else { return (km, said) };
        let mut read = Vec::new();
        for (id, v) in keys {
            let Some(en) = entry(id).filter(|x| x.rebindable) else {
                said.push(tr!("keys.file.fixed", id = id.clone()));
                continue;
            };
            let Some(list) = v.as_array() else {
                said.push(tr!("keys.file.not_a_list", id = id.clone()));
                continue;
            };
            let mut chords = Vec::new();
            for w in list.iter().filter_map(Value::as_str) {
                match Chord::parse(w) {
                    Some(c) => chords.push(c),
                    None => said.push(tr!("keys.file.not_a_key", id = id.clone(), typed = format!("{w:?}"))),
                }
            }
            if chords.is_empty() && !list.is_empty() {
                continue;
            }
            // Its defaults are free for another key of the file, whichever comes first.
            km.changed.insert(en.id.to_string(), Vec::new());
            read.push((en.id, chords));
        }
        for (id, chords) in read {
            if let Err(why) = km.set(id, chords) {
                said.push(format!("keys.json: {id}: {why}"));
                // It keeps its defaults; where one of them is another's by now, it has no key.
                let _ = km.reset(id);
            }
        }
        (km, said)
    }

    /// The person's own chords, in words, by binding.
    pub fn changed_words(&self) -> BTreeMap<String, Vec<String>> {
        self.changed.iter().map(|(id, chords)| (id.clone(), chords.iter().map(Chord::words).collect())).collect()
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        format!("{}\n", serde_json::to_string_pretty(&json!({"format": FORMAT, "keys": self.changed_words()})).unwrap_or_default())
    }
}

thread_local! {
    static CURRENT: RefCell<Keymap> = RefCell::new(Keymap::default());
}

/// Read the current keymap.
pub fn with<R>(f: impl FnOnce(&Keymap) -> R) -> R {
    CURRENT.with(|k| f(&k.borrow()))
}

/// Make `km` the current keymap.
pub fn install(km: Keymap) {
    CURRENT.with(|k| *k.borrow_mut() = km);
}

/// Load the person's keys from the settings folder into the current keymap; what was left out, in words.
pub fn load(settings: &ecad_engine::cables::views::Settings) -> Vec<String> {
    match settings.read_text(FILE_NAME, MAX_FILE_BYTES) {
        Ok(Some(text)) => {
            let (km, said) = Keymap::from_text(&text);
            install(km);
            said
        }
        Ok(None) => {
            install(Keymap::default());
            Vec::new()
        }
        Err(why) => {
            install(Keymap::default());
            vec![why.to_string()]
        }
    }
}

/// Change `id` to `chords` (`None`: back to its defaults) in the current keymap and write the file.
///
/// # Errors
/// The change is refused ([`Keymap::set`]), or the file cannot be written (the change holds for this run).
pub fn change(settings: &ecad_engine::cables::views::Settings, id: &str, chords: Option<Vec<Chord>>) -> Result<(), KeyError> {
    let mut km = with(Keymap::clone);
    match chords {
        Some(c) => km.set(id, c)?,
        None => km.reset(id)?,
    }
    replace(settings, km)
}

/// Make `km` the current keymap and write the file; the default one gives every key its defaults again.
///
/// # Errors
/// The file cannot be written (the change holds for this run).
pub fn replace(settings: &ecad_engine::cables::views::Settings, km: Keymap) -> Result<(), KeyError> {
    let (text, own) = (km.to_text(), km.is_any_changed());
    install(km);
    if !own && settings.read_text(FILE_NAME, MAX_FILE_BYTES).ok().flatten().is_none() {
        return Ok(());
    }
    Ok(settings.write_text(FILE_NAME, &text)?)
}

/// The first chord of `id` as key caps show it.
pub fn first_words(id: &str) -> Option<String> {
    with(|k| k.chords(id).first().map(Chord::words))
}

/// Whether `e` presses a chord of `id`.
pub(crate) fn is(e: &eframe::egui::Event, id: &str) -> bool {
    with(|k| k.chords(id)).iter().any(|c| c.is_event(e))
}

/// Take `id`'s chord pressed this frame (any of its chords), once. Whether one was.
pub fn take(ctx: &eframe::egui::Context, id: &str) -> bool {
    take_chord(ctx, id).is_some()
}

/// The chord of `id` that was pressed this frame, taken from the frame's input.
pub fn take_chord(ctx: &eframe::egui::Context, id: &str) -> Option<Chord> {
    let chords = with(|k| k.chords(id));
    ctx.input_mut(|i| {
        for c in chords {
            if let Some(at) = i.events.iter().position(|e| c.is_event(e)) {
                i.events.remove(at);
                return Some(c);
            }
        }
        None
    })
}

/// The first chord of `id` as an egui chord, for the places that start an action by it.
pub fn first(id: &str) -> Option<Chord> {
    with(|k| k.chords(id).first().copied())
}
