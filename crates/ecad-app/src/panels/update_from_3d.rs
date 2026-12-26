//! Update from 3D in the window: what the enclosure's link to its 3D design is now, and the one press that takes the drawing 3D sent.
//!
//! # Semantics
//! - Reading the exchange folder and working out the plan run on the background pool ([`ecad_engine::from_3d::Source`]); the window's thread
//!   only starts them and takes what they found. The change itself is the `panelfrom3d` command, one step to undo.
//! - Nothing is chosen first. A plan with no question is taken at once. One with questions opens the list of them
//!   ([`super::questions_from_3d`]), and nothing is recorded until its **Update**.
//! - What is asked is of one drawing and one state of the project. When the project changes or 3D sends again while the list is open, the
//!   list is made again and says so; an answer given stays on a question that asks the same. **Update** looks once more before it records.
//! - The folder is looked into every [`EVERY`] seconds, only while the card or the enclosure's form shows the state, and a drawing is read
//!   again only when its file changed.
//!
//! Excludes the questions themselves ([`ecad_electrical::panel::from_3d`]) and the card ([`super::three_d`]).

use std::sync::Arc;
use std::time::{Duration, Instant};

use ecad_electrical::CmdError;
use ecad_electrical::checks::Sentence;
use ecad_electrical::panel::drawing_file::DrawingFile;
use ecad_electrical::panel::from_3d::Plan;
use ecad_electrical::panel::from_3d::link::{Paneldetach, PaneldetachParams, Panelfollow, PanelfollowParams};
use ecad_engine::background::{At, Jobs};
use ecad_engine::from_3d::Source;
use ecad_engine::from_3d::commands::{Panelfrom3d, Panelfrom3dParams, UpdateAnswer};
use ecad_engine::underlay::exchange_folder::DrawingsNow;
use ecad_model::objects::panel::in_3d::LinkTo3d;
use ecad_model::{EnclosureId, ProjectId};
use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;
use eframe::egui;

use super::questions_from_3d::{Asked, Out, Questions};
use crate::shell::app::App;

/// How often the folder is looked into while the state is shown, in seconds.
const EVERY: f64 = 2.0;
/// How soon a frame comes to take what a running look found.
const SOON: Duration = Duration::from_millis(50);

/// What lies in the folder for an enclosure.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) enum Sent {
    #[default]
    Nothing,
    /// A drawing, by its fingerprint, and when it was written (ms since the epoch).
    Drawing { at: Option<u64>, fingerprint: String },
    /// A file that cannot be used, and why.
    Unusable { why: String },
}

/// The state of an enclosure's link to 3D, as the window says it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum State {
    /// The folder was not looked into yet.
    Looking,
    NothingSent,
    /// The last drawing sent was taken, or none lies in the folder any more.
    UpToDate,
    Waiting {
        at: Option<u64>,
    },
    Detached,
    Unusable {
        why: String,
    },
}

impl State {
    /// Its words, and the tone of its pill.
    pub(crate) fn words(&self) -> (Tone, String) {
        match self {
            State::Looking => (Tone::Neutral, tr!("panels.update_3d.state_looking").to_string()),
            State::NothingSent => (Tone::Neutral, tr!("panels.update_3d.state_nothing_sent").to_string()),
            State::UpToDate => (Tone::Ok, tr!("panels.update_3d.state_up_to_date").to_string()),
            State::Waiting { at } => (Tone::Warning, waiting(*at)),
            State::Detached => (Tone::Neutral, tr!("panels.update_3d.state_detached").to_string()),
            State::Unusable { .. } => (Tone::Error, tr!("panels.update_3d.state_unusable").to_string()),
        }
    }
}

/// `A drawing from 3D is waiting, sent at 14:05`; an older one by its age in days.
fn waiting(at: Option<u64>) -> String {
    const DAY: u64 = 24 * 60 * 60 * 1000;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
    match at {
        None => tr!("panels.update_3d.state_waiting").to_string(),
        Some(at) => match now.saturating_sub(at) / DAY {
            0 => tr!("panels.update_3d.state_waiting_time", time = (crate::shell::host::host().local_time)(at, false)),
            days => tr!("panels.update_3d.state_waiting_days", n = days),
        },
    }
}

/// What the folder held for one enclosure when it was last looked into.
#[derive(Debug, Clone)]
struct Seen {
    enclosure: EnclosureId,
    code: String,
    files: DrawingsNow,
    sent: Sent,
}

/// What a look at the drawing found.
#[derive(Debug)]
enum Looked {
    NoFolder,
    NothingSent,
    Refused(CmdError),
    Plan(Arc<DrawingFile>, Box<Plan>),
}

/// What a look is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum For {
    /// Update from 3D was pressed.
    Press,
    /// The project changed, or 3D sent again, while the questions are open.
    Refresh,
    /// The questions' Update was pressed.
    Answers,
}

#[derive(Debug, Clone)]
struct Look {
    enclosure: EnclosureId,
    code: String,
    /// The project's change count when it started.
    at: u64,
    what: For,
}

/// The window's side of the link to 3D.
#[derive(Debug, Default)]
pub(crate) struct From3d {
    /// The questions, while they are open.
    pub(crate) questions: Option<Questions>,
    look: Option<Look>,
    looks: Jobs<Looked>,
    /// Counts the looks started or given up: the result of an earlier one is dropped.
    serial: u64,
    /// The enclosure whose state a frame showed, until the folder was looked into for it.
    wanted: Option<(EnclosureId, String)>,
    seen: Option<Seen>,
    watches: Jobs<Seen>,
    /// When the folder was last looked into, in the window's time.
    watched: f64,
}

impl From3d {
    /// Whether a look at the drawing is running.
    pub(crate) fn is_looking(&self) -> bool {
        self.look.is_some()
    }

    /// Give up what is asked and what runs.
    fn stop(&mut self) {
        self.questions = None;
        self.look = None;
        self.serial += 1;
    }
}

fn ms(t: std::time::SystemTime) -> Option<u64> {
    u64::try_from(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).ok()
}

impl App {
    /// The state of `enclosure`'s link, for a frame that shows it: the folder is looked into while it does.
    pub(crate) fn state_from_3d(&mut self, enclosure: EnclosureId, code: &str) -> State {
        let record = self.enclosure_in_3d(enclosure);
        let s = &mut self.shell.panels.from_3d;
        s.wanted = Some((enclosure, code.to_string()));
        if record.as_ref().is_some_and(|(link, _)| *link == LinkTo3d::Detached) {
            return State::Detached;
        }
        let Some(seen) = s.seen.as_ref().filter(|x| x.enclosure == enclosure && x.code == code) else { return State::Looking };
        match (&seen.sent, record) {
            (Sent::Nothing, None) => State::NothingSent,
            (Sent::Nothing, Some(_)) => State::UpToDate,
            (Sent::Drawing { fingerprint, .. }, Some((_, taken))) if *fingerprint == taken => State::UpToDate,
            (Sent::Drawing { at, .. }, _) => State::Waiting { at: *at },
            (Sent::Unusable { why }, _) => State::Unusable { why: why.clone() },
        }
    }

    /// Whether `enclosure` follows 3D, and the fingerprint of the drawing it took; `None` when it took none.
    fn enclosure_in_3d(&mut self, enclosure: EnclosureId) -> Option<(LinkTo3d, String)> {
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| {
            let said = p.ledger.document().enclosures().get(&enclosure)?.in_3d.as_ref()?;
            Some((said.link, said.taken.0.hex()))
        })
        .ok()
        .flatten()
    }

    /// The code of `enclosure`'s location (`+CP1`).
    pub(crate) fn enclosure_code(&mut self, enclosure: EnclosureId) -> String {
        let Some(p) = self.project.clone() else { return String::new() };
        p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            doc.enclosures().get(&enclosure).map(|e| ecad_electrical::panel::checks::code(doc, e)).unwrap_or_default()
        })
        .unwrap_or_default()
    }

    /// What a look needs of the project, with its id and its change count.
    fn source_3d(&mut self, enclosure: EnclosureId) -> Option<(Source, ProjectId, u64)> {
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| (Source::of(p, enclosure), p.id, p.change_count())).ok()
    }

    /// Update from 3D: look at the drawing 3D sent of `enclosure`, then take it or ask.
    pub(crate) fn update_from_3d(&mut self, enclosure: EnclosureId, code: &str) {
        if !self.shell.panels.from_3d.is_looking() && self.shell.panels.from_3d.questions.is_none() {
            self.settings.underlay_tab.error = None;
            self.settings.underlay_tab.result = None;
            self.look_from_3d(enclosure, code, For::Press);
        }
    }

    fn look_from_3d(&mut self, enclosure: EnclosureId, code: &str, what: For) {
        let Some((source, project, at)) = self.source_3d(enclosure) else {
            self.shell.panels.from_3d.stop();
            return;
        };
        let s = &mut self.shell.panels.from_3d;
        s.serial += 1;
        s.look = Some(Look { enclosure, code: code.to_string(), at, what });
        s.looks.spawn(At { project, head: s.serial }, move || {
            if !source.has_folder() {
                return Looked::NoFolder;
            }
            let Some(sent) = source.sent() else { return Looked::NothingSent };
            match sent.drawing.and_then(|f| source.plan(&f).map(|plan| (f, plan))) {
                Ok((file, plan)) => Looked::Plan(Arc::new(file), Box::new(plan)),
                Err(e) => Looked::Refused(e),
            }
        });
    }

    /// Every frame: take what the looks found, and look into the folder when its state is shown.
    pub(crate) fn poll_from_3d(&mut self, ctx: &egui::Context) {
        self.take_look_3d();
        self.watch_questions_3d();
        self.watch_folder_3d(ctx);
        let s = &self.shell.panels.from_3d;
        if s.look.is_some() || s.watches.running() > 0 {
            ctx.request_repaint_after(SOON);
        }
    }

    /// Wait for what runs for the link to 3D, at most `timeout`, and take it (tests and headless runs; the window never waits).
    /// Whether nothing runs any more.
    pub fn wait_from_3d(&mut self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        while self.shell.panels.from_3d.look.is_some() || self.shell.panels.from_3d.watches.running() > 0 {
            let left = end.saturating_duration_since(Instant::now());
            let s = &mut self.shell.panels.from_3d;
            if !(s.looks.wait(left) && s.watches.wait(left)) {
                return false;
            }
            self.take_look_3d();
            self.take_watch_3d();
        }
        true
    }

    fn take_look_3d(&mut self) {
        if self.shell.panels.from_3d.look.is_none() {
            return;
        }
        let Some((_, project, now)) = self.shell.panels.from_3d.look.as_ref().map(|l| l.enclosure).and_then(|e| self.source_3d(e)) else {
            self.shell.panels.from_3d.stop();
            return;
        };
        let s = &mut self.shell.panels.from_3d;
        let Some(found) = s.looks.take(At { project, head: s.serial }).pop() else {
            // The project was changed for another one: its look is not of this one.
            if s.looks.running() == 0 {
                s.stop();
            }
            return;
        };
        let Some(look) = s.look.take() else { return };
        if look.at != now {
            self.look_from_3d(look.enclosure, &look.code, look.what);
            return;
        }
        let found = found.unwrap_or_else(|e| Looked::Refused(CmdError::refused(e.to_string())));
        match (found, look.what) {
            (Looked::NoFolder, _) => self.refused_3d(tr!("panels.three_d.no_home_folder").to_string()),
            (Looked::NothingSent, _) => self.refused_3d(tr!("panels.update_3d.nothing_sent", code = look.code)),
            (Looked::Refused(e), _) => self.refused_3d(e.to_string()),
            (Looked::Plan(file, plan), For::Press) if plan.questions.is_empty() => self.take_from_3d(look.enclosure, &look.code, file, Vec::new()),
            (Looked::Plan(file, plan), For::Press) => {
                self.shell.panels.from_3d.questions = Some(Questions::new(look.code, now, file, *plan));
            }
            (Looked::Plan(file, plan), what) => {
                let Some(q) = &mut self.shell.panels.from_3d.questions else { return };
                let asked = q.renew(now, file.clone(), *plan);
                if what == For::Answers && asked == Asked::TheSame {
                    let answers = q.answers();
                    self.take_from_3d(look.enclosure, &look.code, file, answers);
                }
            }
        }
    }

    /// Say why the update cannot go on: among the questions while they are open, else where the update was pressed.
    fn refused_3d(&mut self, why: String) {
        if let Some(q) = &mut self.shell.panels.from_3d.questions {
            q.error = Some(why);
            return;
        }
        self.ribbon.said = Some(why.clone());
        self.settings.underlay_tab.result = None;
        self.settings.underlay_tab.error = Some(why);
    }

    /// Say what a step of the link did: at the top of the page, on the card and in the enclosure's form.
    fn done_3d(&mut self, words: String) {
        self.shell.tools.intent.note = Some(words.clone());
        self.settings.underlay_tab.error = None;
        self.settings.underlay_tab.result = self.panel.active.map(|page| (page, words));
    }

    /// Record the update: `file` as it was read, with the answers.
    fn take_from_3d(&mut self, enclosure: EnclosureId, code: &str, file: Arc<DrawingFile>, answers: Vec<UpdateAnswer>) {
        let Some(p) = self.project.clone() else { return };
        let params =
            Panelfrom3dParams { enclosure: Some(enclosure), drawing: Some(file.fingerprint.0.clone()), answers, ..Panelfrom3dParams::default() };
        let _ = p.configure(&mut self.cad.session, |p| p.storage.from_3d.drawing = Some(file));
        match self.call::<Panelfrom3d>(params) {
            Ok(reply) => {
                let said: Option<Sentence> = p.configure(&mut self.cad.session, |p| p.storage.from_3d.said.take()).ok().flatten();
                self.shell.panels.from_3d.stop();
                if let Some(page) = reply.page {
                    self.set_workspace(crate::shell::Workspace::Panels);
                    self.shell.state.set_tab(crate::shell::Tab::Layout);
                    let _ = self.show_page(page);
                }
                let what = said.map_or(reply.message, |s| crate::text::said(&s));
                self.done_3d(tr!("panels.update_3d.done", code = code.to_string(), what = what));
            }
            Err(e) => self.refused_3d(e.to_string()),
        }
    }

    /// Detach from 3D, or follow it again.
    pub(crate) fn link_to_3d(&mut self, enclosure: EnclosureId, code: &str, link: LinkTo3d) {
        let done = match link {
            LinkTo3d::Detached => self.call::<Paneldetach>(PaneldetachParams { enclosure: Some(enclosure), ..Default::default() }).map(drop),
            LinkTo3d::Follows => self.call::<Panelfollow>(PanelfollowParams { enclosure: Some(enclosure), ..Default::default() }).map(drop),
        };
        match (done, link) {
            (Ok(()), LinkTo3d::Detached) => self.done_3d(tr!("panels.update_3d.detached_now", code = code.to_string())),
            (Ok(()), LinkTo3d::Follows) => self.done_3d(tr!("panels.update_3d.follows_now", code = code.to_string())),
            (Err(e), _) => self.refused_3d(e.to_string()),
        }
    }

    /// While the questions are open: make them again when the project changed or 3D sent again.
    fn watch_questions_3d(&mut self) {
        let s = &mut self.shell.panels.from_3d;
        let Some(q) = &s.questions else { return };
        let (enclosure, code) = (q.enclosure(), q.code.clone());
        s.wanted = Some((enclosure, code.clone()));
        if s.look.is_some() {
            return;
        }
        let newer = s.seen.as_ref().filter(|x| x.enclosure == enclosure).is_some_and(|x| match &x.sent {
            // Another drawing than the one asked about, unless the list was made after the folder was looked into.
            Sent::Drawing { fingerprint, .. } => *fingerprint != q.drawing() && x.files != q.files,
            _ => false,
        });
        let asked_at = q.at;
        match self.source_3d(enclosure) {
            Some((_, _, now)) if now == asked_at && !newer => {}
            Some(_) => {
                if let (Some(q), Some(seen)) = (&mut self.shell.panels.from_3d.questions, &self.shell.panels.from_3d.seen) {
                    q.files = seen.files.clone();
                }
                self.look_from_3d(enclosure, &code, For::Refresh);
            }
            None => self.shell.panels.from_3d.stop(),
        }
    }

    fn take_watch_3d(&mut self) {
        let s = &mut self.shell.panels.from_3d;
        for (_, done) in s.watches.take_any() {
            // A look that failed leaves what was seen; the next one tries again.
            if let Ok(seen) = done {
                s.seen = Some(seen);
            }
        }
    }

    fn watch_folder_3d(&mut self, ctx: &egui::Context) {
        self.take_watch_3d();
        let now = ctx.input(|i| i.time);
        let s = &mut self.shell.panels.from_3d;
        let Some((enclosure, code)) = s.wanted.take() else { return };
        let known = s.seen.clone().filter(|x| x.enclosure == enclosure && x.code == code);
        let due = s.watched + EVERY - now;
        if s.watches.running() > 0 {
            s.wanted = Some((enclosure, code));
            return;
        }
        if known.is_some() && due > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(due));
            return;
        }
        s.watched = now;
        let Some((source, project, _)) = self.source_3d(enclosure) else { return };
        self.shell.panels.from_3d.watches.spawn(At { project, head: 0 }, move || {
            let files = source.drawings_now();
            if let Some(known) = known.filter(|k| k.files == files) {
                return known;
            }
            let sent = match source.sent() {
                None => Sent::Nothing,
                Some(s) => match s.drawing {
                    Ok(f) => Sent::Drawing { at: s.at.and_then(ms), fingerprint: f.fingerprint.0 },
                    Err(e) => Sent::Unusable { why: e.to_string() },
                },
            };
            Seen { enclosure, code, files, sent }
        });
    }

    /// The questions, while they are open.
    pub(crate) fn from_3d_window(&mut self, ctx: &egui::Context) {
        let writable = self.writable();
        let s = &mut self.shell.panels.from_3d;
        let looking = s.look.is_some();
        let Some(q) = &mut s.questions else { return };
        let (enclosure, code) = (q.enclosure(), q.code.clone());
        match q.show(ctx, looking, writable) {
            Some(Out::Update) => self.look_from_3d(enclosure, &code, For::Answers),
            Some(Out::Cancel) => self.shell.panels.from_3d.stop(),
            None => {}
        }
    }
}
