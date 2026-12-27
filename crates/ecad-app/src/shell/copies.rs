//! The daily copies of a project ([`ecad_engine::copies`]): asked for once a project is open, and offered when its file
//! cannot be read. The number kept and the folder are settings of this computer (Settings ▸ Projects and copies).

use std::path::{Path, PathBuf};

use ecad_engine::copies::{Daily, DailyCopy, copies_of, day_of, open_as_new};
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui;

use crate::shell::app::{AfterClose, App};

/// A copy's button in the offer, before its day.
pub const OFFERED: &str = "ecad.copies.open.";
/// The folder of the copies in the program's settings folder.
const FOLDER: &str = "copies";
/// The height of the offer's list, and of a row.
const LIST_H: f32 = 8.0 * ROW_H;
const ROW_H: f32 = 32.0;

/// A project file that could not be read whole, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unread {
    pub path: PathBuf,
    pub why: String,
    /// What can be read of it is open, read-only.
    pub shown: bool,
}

/// The copies offered for a file that could not be read whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    file: Unread,
    copies: Vec<DailyCopy>,
    error: Option<String>,
}

/// A day `YYYY-MM-DD` as dates are shown, `25-Dec-2026`.
fn day_words(day: &str) -> String {
    chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").map_or_else(|_| day.to_string(), |d| d.format("%d-%b-%Y").to_string())
}

impl App {
    /// ECAD's own folder for the copies; `None` without a settings folder.
    pub(crate) fn own_copies_folder(&self) -> Option<PathBuf> {
        crate::shell::host::host().settings.dir().map(|d| d.join(FOLDER))
    }

    /// The folder chosen in Settings, if one is.
    fn chosen_copies_folder(&self) -> Option<PathBuf> {
        Some(self.shell.state.copies_folder.trim()).filter(|f| !f.is_empty()).and_then(|f| self.resolve(f).ok())
    }

    /// The folders daily copies are looked for in: the chosen one, then ECAD's own.
    pub(crate) fn copies_folders(&self) -> Vec<PathBuf> {
        [self.chosen_copies_folder(), self.own_copies_folder()].into_iter().flatten().collect()
    }

    /// Ask for the day's copy of the project opened, and look for copies of a file that could not be read. Called every
    /// frame, so the settings of this computer are known by then.
    pub(crate) fn tend_copies(&mut self) {
        if std::mem::take(&mut self.files.copy_due)
            && let Some(p) = self.project.clone()
            && let Some(folder) = self.chosen_copies_folder().or_else(|| self.own_copies_folder())
        {
            let daily = Daily { folder, keep: self.shell.state.copies_kept, day: day_of((crate::shell::host::host().now_ms)()) };
            // A project that is busy or closed again needs none.
            let _ = p.want_daily_copy(&mut self.cad.session, daily);
        }
        if let Some(file) = self.files.unread.take() {
            let folders = self.copies_folders();
            let mut copies: Vec<DailyCopy> = folders.iter().flat_map(|f| copies_of(f, &file.path)).collect();
            if copies.is_empty() {
                return;
            }
            // Stable: those of one folder stay in the order they were made unless the other has some too.
            if folders.len() > 1 {
                copies.sort_by(|a, b| b.day.cmp(&a.day));
                copies.dedup();
            }
            if !file.shown {
                // The offer says it instead.
                self.dialogs.notice = None;
                self.files.dialog = None;
            }
            self.files.offer = Some(Offer { file, copies, error: None });
        }
    }

    /// Open `copy` as a new file beside the one that cannot be read, or in the folder for new projects when that one's
    /// folder cannot be written.
    fn open_copy(&mut self, file: &Path, copy: &DailyCopy) -> std::io::Result<()> {
        let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let name = tr!("shell.copies.file_name", name = stem, day = copy.day);
        let named = |n: u32| if n == 1 { name.clone() } else { format!("{name} {n}") };
        let other = self.resolve(&self.in_default_folder("")).ok();
        let made = open_as_new(copy, file, other.as_deref(), named)?;
        self.files.pending_open = Some(made.to_string_lossy().into_owned());
        self.close_then(AfterClose::Open);
        Ok(())
    }

    /// The question which day's copy to open.
    pub(crate) fn copies_dialog(&mut self, ctx: &egui::Context, offer: &Offer) {
        let name = offer.file.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let heading =
            if offer.file.shown { tr!("shell.copies.damaged", name = name.clone()) } else { tr!("shell.copies.cannot_be_read", name = name.clone()) };
        let mut picked = None;
        let shown = Dialog::new(egui::Id::unique("ecad_app_copies"), &heading, "ecad.copies").medium().show(
            ctx,
            |ui| {
                prim::body(ui, &offer.file.why, false);
                prim::body(ui, &tr!("shell.copies.offer", name = name.clone()), true);
                if let Some(e) = &offer.error {
                    prim::note(ui, e, Tone::Error);
                }
                ui.allocate_ui(egui::vec2(ui.available_width(), LIST_H.min(ROW_H * (offer.copies.len() + 1) as f32)), |ui| {
                    ecad_widgets::paging::list(ui, egui::Id::unique("ecad.copies.pick"), offer.copies.len(), ROW_H, None, |ui, i| {
                        if let Some(c) = offer.copies.get(i)
                            && action(
                                ui,
                                &tr!("shell.copies.open_day", day = day_words(&c.day)),
                                Kind::Secondary,
                                &format!("{OFFERED}{}", c.day),
                                None,
                            )
                            .clicked()
                        {
                            picked = Some(c.clone());
                        }
                    });
                });
            },
            |ui| action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.copies.cancel", None).clicked(),
        );
        if let Some(c) = picked {
            self.files.offer = None;
            if let Err(e) = self.open_copy(&offer.file.path, &c) {
                self.files.offer = Some(Offer { error: Some(e.to_string()), ..offer.clone() });
            }
            ctx.request_repaint();
        } else if shown.footer || shown.closed {
            self.files.offer = None;
        }
    }
}
