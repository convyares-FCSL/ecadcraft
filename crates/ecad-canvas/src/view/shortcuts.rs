// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The keys of the commands while nothing else has the keyboard.

use egui::{Event, Key, KeyboardShortcut, Modifiers};
use serde_json::Value;

use super::{CadApp, framework};
use crate::own::session::command_specs;

/// Switches: they leave the running command alone.
const SWITCHES: [&str; 6] = ["osnap", "grid", "ortho", "snap", "polar", "otrack"];

/// A key as the commands name it, "Cmd+Shift+Z" or "F8". `Cmd` is Ctrl where there is no ⌘.
pub(super) fn parse(text: &str) -> Option<KeyboardShortcut> {
    let (mods, key) = text.rsplit_once('+').unwrap_or(("", text));
    let mut held = Modifiers::NONE;
    for m in mods.split('+').filter(|m| !m.is_empty()) {
        held |= match m {
            "Cmd" => Modifiers::COMMAND,
            "Ctrl" => Modifiers::CTRL,
            "Shift" => Modifiers::SHIFT,
            "Alt" => Modifiers::ALT,
            _ => return None,
        };
    }
    Some(KeyboardShortcut::new(held, Key::from_name(key)?))
}

/// Runs the commands whose keys were pressed.
pub(super) fn take(app: &mut CadApp, ctx: &egui::Context) {
    let caught = std::mem::take(&mut app.fired_edits);
    if app.hidden || app.closing.is_some() || framework::widget_has_keyboard(ctx) {
        return;
    }
    // Copy, cut and paste come as events, not keys.
    let mut commands = caught;
    ctx.input(|i| {
        commands.extend(i.events.iter().filter_map(|e| match e {
            Event::Copy => Some(if i.modifiers.shift { "copybase" } else { "copyclip" }),
            Event::Cut => Some("cutclip"),
            Event::Paste(_) => Some("pasteclip"),
            _ => None,
        }));
    });
    // The keys with more held first: Shift+Ctrl+Z is not Ctrl+Z.
    let mut keys: Vec<_> = command_specs().iter().filter_map(|c| Some((parse(c.shortcut?)?, c.id))).collect();
    keys.sort_by_key(|(k, _)| std::cmp::Reverse([k.modifiers.shift, k.modifiers.alt].into_iter().filter(|held| *held).count()));
    ctx.input_mut(|i| commands.extend(keys.iter().filter(|(k, _)| i.consume_shortcut(k)).map(|(_, id)| *id)));
    let mut done: Vec<&str> = Vec::new();
    for id in commands {
        if done.contains(&id) {
            continue;
        }
        done.push(id);
        if SWITCHES.contains(&id) {
            // What it says is printed either way.
            drop(app.run(id, Value::Null));
        } else {
            app.start(id);
        }
        if matches!(id, "copyclip" | "cutclip" | "copybase") {
            // egui sends a paste only when the computer's clipboard holds something.
            ctx.copy_text("ECADCraft drawing".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::Page;
    use super::*;

    #[test]
    fn undo_and_redo_by_their_keys() {
        let mut page = Page::new();
        page.app.cmdline("line 0,0 10,0 ");
        let shapes = |page: &Page| page.app.session.doc().unwrap().model.iter().count();
        let press = |page: &mut Page, modifiers| {
            page.events(vec![Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers }]);
        };
        press(&mut page, Modifiers::COMMAND);
        assert_eq!(shapes(&page), 0);
        press(&mut page, Modifiers::COMMAND | Modifiers::SHIFT);
        assert_eq!(shapes(&page), 1);
    }

    #[test]
    fn a_page_that_is_not_shown_takes_no_keys() {
        let mut page = Page::new();
        page.app.cmdline("line 0,0 10,0 ");
        page.app.hidden = true;
        let undo = Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
        page.events(vec![Event::Copy, undo]);
        assert!(page.app.session.running.is_none());
        assert_eq!(page.app.session.doc().unwrap().model.iter().count(), 1);
        // A command that asks hears no typing, and Escape ends it.
        page.app.cmdline("line 0,0");
        page.events(vec![Event::Text("5,5".into())]);
        assert!(page.app.cmd.buffer.is_empty() && page.app.session.prompting());
        page.keys(&["Escape"]);
        assert!(!page.app.session.prompting());
    }

    #[test]
    fn a_switch_leaves_the_running_command_alone() {
        let mut page = Page::new();
        page.app.cmdline("line 0,0");
        let before = page.app.session.settings.orthomode;
        page.keys(&["F8"]);
        assert_ne!(page.app.session.settings.orthomode, before);
        assert!(page.app.session.prompting());
    }
}
