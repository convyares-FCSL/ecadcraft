//! What a report of a problem can take along: a picture of the window, pictures of the person's own and the project file. All of
//! it is off until ticked.
//!
//! # Semantics
//! - The window is pictured without the report in front of it: the report steps aside, and comes back with the picture. Taken
//!   again, it stays away for [`ASIDE`] seconds, to bring up what is to be seen.
//! - An address carries no file, so **Open on GitHub** puts the files in a folder of ECAD's own
//!   ([`ecad_engine::problem_report`]) and opens it, to drag them into the form.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ecad_engine::ProjectError;
use ecad_engine::images::commands::size_words;
use ecad_engine::problem_report::{self as files, Picture};
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Button, Checkbox, IconButton, Tone};
use ecad_widgets::tokens::{Icon, line, size, space};
use eframe::egui::{self, ColorImage, TextureHandle};

use crate::AppError;
use crate::shell::app::App;
use crate::shell::pick::PickFor;

/// Stable ids.
pub const WINDOW_PICTURE: &str = "ecad.report.window";
pub const AGAIN: &str = "ecad.report.window.again";
pub const ADD: &str = "ecad.report.add_picture";
pub const TAKE_OFF: &str = "ecad.report.take_off";
pub const PROJECT: &str = "ecad.report.project";

/// How long the report steps aside before the window is pictured again, in seconds.
pub const ASIDE: f64 = 5.0;
/// How long the window's picture is waited for, in seconds.
const MOST: f64 = 5.0;
/// The widest the window's picture and one of the person's own are shown, and the highest.
const WINDOW_W: f32 = 320.0;
const OWN_W: f32 = 120.0;
const OWN_H: f32 = 90.0;

/// Where the window's picture is put once it is taken.
type Slot = Arc<Mutex<Option<Arc<ColorImage>>>>;

/// The window's picture on its way.
#[derive(Debug, Clone)]
enum Taking {
    /// It is taken at this time.
    At(f64),
    /// It was asked for at this time.
    Asked(f64, Slot),
}

/// A picture as it is shown.
#[derive(Clone)]
struct Shown(TextureHandle);

impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.0.id())
    }
}

/// What goes along.
#[derive(Debug, Clone, Default)]
pub struct Attached {
    /// The window's picture is ticked, and the picture.
    with_window: bool,
    window: Option<(Arc<ColorImage>, Shown)>,
    taking: Option<Taking>,
    own: Vec<(Picture, Shown)>,
    project: bool,
    /// Why something could not be taken along.
    pub(super) refused: Option<String>,
}

impl Attached {
    /// Whether the report is out of the way of the window's picture.
    pub(crate) fn aside(&self) -> bool {
        self.taking.is_some()
    }

    /// Whether files go along.
    fn any(&self) -> bool {
        self.with_window || self.project || !self.own.is_empty()
    }

    /// The files, by name; `project` is the project's.
    fn files(&self, project: Option<&Path>) -> Result<Vec<(String, Vec<u8>)>, ProjectError> {
        let mut out = Vec::new();
        if let Some((image, _)) = self.window.as_ref().filter(|_| self.with_window) {
            let rgb = image.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
            let size = image.size.map(|n| u32::try_from(n).unwrap_or(0));
            out.push((files::WINDOW.to_string(), files::png(size, rgb)?));
        }
        out.extend((1..).zip(&self.own).map(|(n, (p, _))| (format!("picture-{n}.{}", p.ending), p.bytes.clone())));
        if let Some(path) = project.filter(|_| self.project) {
            out.push((files::PROJECT.to_string(), files::project_zip(path)?));
        }
        Ok(out)
    }

    /// The ticks and pictures; `project` is the project's file. Whether a picture is to be chosen.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, project: Option<&Path>, can_pick: bool) -> bool {
        let now = ui.input(|i| i.time);
        let r = Checkbox::new(&mut self.with_window, tr!("shell.report.window_picture")).show(ui);
        prim::author_id(&r, WINDOW_PICTURE);
        if r.changed() {
            self.window = None;
            self.taking = self.with_window.then_some(Taking::At(now));
        }
        if let Some((_, texture)) = &self.window {
            ui.horizontal(|ui| {
                picture(ui, texture, [WINDOW_W, f32::INFINITY], tr!("shell.report.window_picture"));
                ui.vertical(|ui| {
                    prim::body(ui, tr!("shell.report.window_shows"), true);
                    let r = ui.add(Button::new(tr!("shell.report.again")));
                    prim::author_id(&r, AGAIN);
                    if r.clicked() {
                        self.taking = Some(Taking::At(now + ASIDE));
                        crate::shell::status_bar::say(ui.ctx(), &tr!("shell.report.taken_soon", n = ASIDE.to_string()));
                    }
                    prim::body(ui, &tr!("shell.report.again_how", n = ASIDE.to_string()), true);
                });
            });
        }
        let add = Button::new(tr!("shell.report.add_picture"));
        let r = ui.add(if can_pick { add } else { add.disabled(tr!("shell.report.no_file_dialog")) });
        prim::author_id(&r, ADD);
        if !self.own.is_empty() {
            let mut off = None;
            ui.horizontal_wrapped(|ui| {
                for (i, (_, texture)) in self.own.iter().enumerate() {
                    let n = (i + 1).to_string();
                    picture(ui, texture, [OWN_W, OWN_H], &tr!("shell.report.own_picture", n = n.clone()));
                    let r = ui.add(IconButton::new(Icon::Close, &tr!("shell.report.take_off", n = n)));
                    prim::author_id(&r, &format!("{TAKE_OFF}.{i}"));
                    if r.clicked() {
                        off = Some(i);
                    }
                }
            });
            if let Some(i) = off {
                self.own.remove(i);
            }
        }
        if let Some(bytes) = project.and_then(files::project_size) {
            let words = tr!("shell.report.project_file", size = size_words(bytes));
            prim::author_id(&Checkbox::new(&mut self.project, &words).show(ui), PROJECT);
            if self.project {
                prim::note(ui, tr!("shell.report.project_holds"), Tone::Warning);
            }
        }
        if self.any() {
            prim::note(ui, tr!("shell.report.files_how"), Tone::Neutral);
        }
        if let Some(why) = &self.refused {
            prim::note(ui, why, Tone::Error);
        }
        r.clicked()
    }
}

/// `texture` shown small, at most `most` wide and high, with a line round it.
fn picture(ui: &mut egui::Ui, texture: &Shown, most: [f32; 2], words: &str) {
    let full = texture.0.size_vec2();
    let small = full * (most[0] / full.x.max(1.0)).min(most[1] / full.y.max(1.0)).min(1.0);
    let r = ui.add(egui::Image::new((texture.0.id(), small)).alt_text(words));
    let edge = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong));
    ui.painter().rect_stroke(r.rect, 0.0, edge, egui::StrokeKind::Outside);
}

impl App {
    /// Take the window's picture when its time has come, and put it in the report.
    pub(crate) fn take_window_picture(&mut self, ctx: &egui::Context) {
        let Some(a) = self.dialogs.report.as_mut().map(|r| &mut r.attached) else { return };
        let now = ctx.input(|i| i.time);
        let again = |seconds: f64| ctx.request_repaint_after(Duration::from_secs_f64(seconds.max(0.0)));
        match &a.taking {
            None => {}
            Some(Taking::At(time)) if now < *time => again(time - now),
            Some(Taking::At(_)) => {
                let slot = Slot::default();
                let (put, wake) = (Arc::clone(&slot), ctx.clone());
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
                    *put.lock().unwrap_or_else(PoisonError::into_inner) = Some(image);
                    wake.request_repaint();
                })));
                a.taking = Some(Taking::Asked(now, slot));
                again(MOST);
            }
            Some(Taking::Asked(since, slot)) => {
                let taken = slot.lock().unwrap_or_else(PoisonError::into_inner).take();
                if let Some(image) = taken {
                    let texture = ctx.load_texture(WINDOW_PICTURE, Arc::clone(&image), egui::TextureOptions::LINEAR);
                    (a.window, a.taking, a.refused) = (Some((image, Shown(texture))), None, None);
                } else if now - since > MOST {
                    a.with_window = a.window.is_some();
                    a.refused = Some(tr!("shell.report.no_window_picture").to_string());
                    a.taking = None;
                } else {
                    again(MOST - (now - since));
                }
            }
        }
    }

    /// Ask for a picture of the person's own.
    pub(super) fn choose_report_picture(&mut self) {
        self.choose_file(PickFor::ReportPicture);
    }

    /// Add the picture at `path` to the report.
    pub(crate) fn report_picture(&mut self, ctx: &egui::Context, path: &Path) {
        let Some(a) = self.dialogs.report.as_mut().map(|r| &mut r.attached) else { return };
        match files::picture(path) {
            Ok(p) => {
                let image = ecad_widgets::rgba_image(p.pixels.px.map(|n| n as usize), &p.pixels.rgba);
                let texture = ctx.load_texture(ADD, image, egui::TextureOptions::LINEAR);
                a.own.push((p, Shown(texture)));
                a.refused = None;
            }
            Err(e) => a.refused = Some(e.to_string()),
        }
    }

    /// The open project's file.
    pub(super) fn report_project(&mut self) -> Option<PathBuf> {
        self.status().and_then(|s| s.file.path).map(PathBuf::from)
    }

    /// Put what goes along in its folder and open that. What to say of it, if anything.
    ///
    /// # Errors
    /// The files could not be put there: the report does not go on without them.
    pub(super) fn hand_over(&self, attached: &Attached, project: Option<&Path>) -> Result<Option<String>, AppError> {
        let host = crate::shell::host::host();
        let any = attached.any();
        let Some(settings) = host.settings.dir() else {
            return if any { Err(AppError::refused(tr!("shell.report.no_folder"))) } else { Ok(None) };
        };
        let put = attached.files(project).and_then(|f| files::put(settings, &f, host.keep_private));
        match put {
            Ok(Some(folder)) => Ok((host.open_folder)(&folder)
                .err()
                .map(|e| tr!("shell.report.folder_does_not_open", folder = folder.display().to_string(), why = e.to_string()))),
            Ok(None) => Ok(None),
            // Nothing goes along: what is left of the report before does not hold this one up.
            Err(_) if !any => Ok(None),
            Err(e) => Err(AppError::refused(tr!("shell.report.files_failed", why = e.to_string()))),
        }
    }
}

/// The room a dialog's body has in the window, with its title, its buttons and its edges off.
pub(super) fn room(ctx: &egui::Context) -> f32 {
    (ctx.content_rect().height() - 2.0 * size::CONTROL - 8.0 * space::L).max(OWN_H)
}
