//! Rename: another name for a project on Home's list, which is what its file is called.

use ecad_text_macros::tr;
use ecad_widgets::control::{self, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui;

use super::{Do, RENAME_DO, RENAME_NAME};
use crate::shell::app::App;

/// What Rename asks.
#[derive(Debug, Clone, Default)]
pub(crate) struct Draft {
    /// The project's file.
    pub(crate) path: String,
    pub(crate) name: String,
    /// Why the name just tried was refused.
    pub(crate) refused: Option<String>,
    focused: bool,
}

impl Draft {
    pub(super) fn of(path: String) -> Self {
        Draft { name: crate::shell::status_bar::name_of(&path), path, ..Draft::default() }
    }
}

/// The Rename dialog.
pub(crate) fn rename_dialog(t: &mut App, ctx: &egui::Context) {
    let Some(d) = &mut t.shell.home.rename else { return };
    let not_yet = d.name.trim().is_empty().then_some(tr!("history.panel.name"));
    let mut enter = false;
    let shown = Dialog::new(egui::Id::unique("ecad.home.rename_dialog"), tr!("commands.actions.rename"), "ecad.home.rename_dialog").small().show(
        ctx,
        |ui| {
            let name = control::row(ui, tr!("history.panel.name"), |ui| {
                TextEntry::new(&mut d.name, tr!("history.panel.name")).author_id(RENAME_NAME).show(ui)
            });
            if name.changed() {
                d.refused = None;
            }
            enter = not_yet.is_none() && name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !std::mem::replace(&mut d.focused, true) {
                name.request_focus();
            }
            match &d.refused {
                Some(why) => prim::note(ui, why, Tone::Error),
                None => prim::note(ui, tr!("shell.home.rename_how"), Tone::Neutral),
            };
        },
        |ui| {
            let rename = action(ui, tr!("commands.actions.rename"), Kind::Primary, RENAME_DO, not_yet).clicked();
            let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.home.rename.cancel", None).clicked();
            (rename, cancel)
        },
    );
    if shown.footer.0 || enter {
        t.home_do(Do::Rename);
    } else if shown.footer.1 || shown.closed {
        t.home_do(Do::CancelRename);
    }
}
