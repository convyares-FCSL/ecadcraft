//! The Release dialog: the pre-release check of the state to
//! be issued, the pending revision's fields, the folder and what will be written, and the question
//! when the folder exists. Non-modal: the user can fix things while it is open, and the check
//! follows (the dialog's copy is taken again only when the kept Checks or the project change).
//!
//! Everything it does goes through the commands' JSON forms: `revision` for a field, `release`
//! to release; the engine's [`ecad_engine::releases::release::View`] is what it shows.

use crate::AppError;
use ecad_text_macros::tr;
use std::collections::BTreeSet;

use ecad_electrical::pages::commands::props::{Revision, RevisionParams};
use ecad_electrical::releases::release::{Accept, Existing, Group, NOT_TICKED, OTHER_REPORT, Provisional};
use ecad_electrical::reports::commands::report::{ReportCmd, ReportParams};
use ecad_engine::releases::commands::ReleaseParams;
use ecad_engine::releases::release::{ReportTick, VIEW_FIELDS, View};
use ecad_widgets::control::TextEntry;
use ecad_widgets::dialog::action;
use ecad_widgets::prim::{self, Button, Kind, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, RichText};
use {ecad_electrical::checks::Check, ecad_electrical::checks::Severity};

/// The window's id and accessible name.
pub(crate) const RELEASE_ID: &str = "ecad.release";
/// Rows shown per group before `Show all N in Checks`.
pub(crate) const ROWS_SHOWN: usize = 5;
/// The width of a name, and of the date beside it.
const NAME_W: f32 = 150.0;
const DATE_W: f32 = 104.0;
/// The clean check's words.
pub(crate) const NOTHING_OPEN: &str = "Nothing open. Ready to release.";

/// What the dialog asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Run this command line (a pending field: `revision {…}`).
    Run(String),
    /// `release` with these parameters.
    Release(ReleaseParams),
    /// Go to this row (the dialog stays open).
    GoTo(Box<Check>),
    /// Reports, BOM tab, Only ? (the `?` parts group).
    ShowReports,
    /// The Finalise numbering dialog (the Provisional group).
    Finalise,
    /// The Checks tab (`Show all N in Checks`).
    ShowChecks,
    /// Save As… (a project never saved).
    SaveAs,
    /// Write the last issued revision's folder again (nothing changed since it).
    WriteIssued(String),
    Close,
}

/// The dialog's state.
#[derive(Debug, Clone, Default)]
pub struct ReleaseDialog {
    /// The shell's slot it fills (no title bar, not movable), or `None` to float.
    pub host: Option<egui::Rect>,
    /// Its workspace is not shown, so it is not drawn.
    pub hidden: bool,
    /// `None`: release the pending revision; `Some`: write that issued revision's folder.
    pub rev: Option<String>,
    /// The engine's view, taken again when [`ReleaseDialog::key`] changes.
    pub view: Option<View>,
    /// (head, Checks revision, report models revision, accept) the view was taken at.
    pub key: Option<u64>,
    /// `Release with 1 error` is ticked.
    pub accept: bool,
    /// The folder typed or browsed to; empty: the default.
    pub folder: String,
    /// The pending fields ([`VIEW_FIELDS`]) as typed, and as last sent.
    pub fields: [String; 9],
    orig: [String; 9],
    /// Groups collapsed (Other starts collapsed).
    pub collapsed: BTreeSet<Group>,
    pub error: Option<String>,
    /// The existing-folder question (the refusal's words), while it is asked.
    pub exists: Option<String>,
    /// The project is read-only: the pending revision cannot be released.
    pub read_only: bool,
    /// The height the "why" note took when last shown: kept while it is gone (`Release with 1 error`
    /// ticked), so Release does not move under the pointer.
    why_room: f32,
}

impl ReleaseDialog {
    pub fn new(rev: Option<String>, read_only: bool) -> Self {
        ReleaseDialog { rev, read_only, collapsed: BTreeSet::from([Group::Other]), ..ReleaseDialog::default() }
    }

    /// Take a fresh view, keeping what the user typed in a field and has not sent.
    pub fn set_view(&mut self, v: View, key: u64) {
        let typed: Vec<Option<String>> = self.fields.iter().zip(self.orig.iter()).map(|(f, o)| (f != o).then(|| f.clone())).collect();
        self.fields = v.fields.clone();
        self.orig = v.fields.clone();
        for (i, t) in typed.into_iter().enumerate() {
            if let (Some(t), Some(slot)) = (t, self.fields.get_mut(i)) {
                *slot = t;
            }
        }
        if self.folder.is_empty()
            && let Some(f) = &v.folder
        {
            self.folder = f.to_string_lossy().into_owned();
        }
        self.view = Some(v);
        self.key = Some(key);
    }

    /// The entry of field `i`, `width` wide (none: the room there is); whether it was just left.
    fn entry(&mut self, ui: &mut egui::Ui, i: usize, label: &str, width: Option<f32>, editable: bool) -> bool {
        let (Some(f), Some(val)) = (VIEW_FIELDS.get(i), self.fields.get_mut(i)) else { return false };
        let id = format!("ecad.release.{f}");
        let mut e = TextEntry::new(val, label).author_id(&id).read_only(!editable);
        if f.ends_with("date") {
            e = e.placeholder("YYYY-MM-DD");
        }
        match width {
            Some(w) => ui.allocate_ui(egui::vec2(w, ecad_widgets::tokens::size::CONTROL), |ui| e.show(ui)).inner.lost_focus(),
            None => e.show(ui).lost_focus(),
        }
    }

    /// The command that stores field `i` as typed; none when it is stored already.
    fn send(&mut self, i: usize) -> Option<Out> {
        let (f, val, orig) = (VIEW_FIELDS.get(i)?, self.fields.get(i)?, self.orig.get_mut(i)?);
        if orig == val {
            return None;
        }
        orig.clone_from(val);
        let p = RevisionParams::one(f, (!val.trim().is_empty()).then(|| val.clone()));
        ecad_engine::commands::line::<Revision>(&p).ok().map(Out::Run)
    }

    /// Who drew, checked or approved the revision, and when: the name in field `i`, its date in the next. Beside a
    /// blank name the last release's is offered, beside a blank date today's.
    fn signed_row(&mut self, ui: &mut egui::Ui, i: usize, label: &str, last: Option<(&str, &str)>, editable: bool) -> Option<Out> {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = ecad_widgets::tokens::space::S;
            let name_left = self.entry(ui, i, label, Some(NAME_W), editable);
            let date = tr!("history.release_dialog.date_of", what = label.to_string());
            let date_left = self.entry(ui, i + 1, &date, Some(DATE_W), editable);
            let blank = |i: usize| self.fields.get(i).is_none_or(|v| v.trim().is_empty());
            let offer = match last {
                _ if !editable => None,
                Some((rev, name)) if blank(i) => {
                    let words = tr!("history.release_dialog.name_as_in_rev", name = name.to_string(), rev = rev.to_string());
                    Some((i, "last", words, name.to_string()))
                }
                _ if blank(i + 1) && !blank(i) => {
                    let today = ecad_engine::pages::commands::sheets::today()?;
                    Some((i + 1, "today", tr!("history.release_dialog.today").to_string(), today))
                }
                _ => None,
            };
            if let Some((at, id, words, value)) = offer {
                let b = ui.add(Button::new(&words).kind(Kind::Quiet).small());
                prim::author_id(&b, &format!("ecad.release.{}.{id}", VIEW_FIELDS.get(i).unwrap_or(&"")));
                if b.clicked() {
                    if let Some(v) = self.fields.get_mut(at) {
                        *v = value;
                    }
                    return self.send(at);
                }
            }
            if name_left {
                self.send(i)
            } else if date_left {
                self.send(i + 1)
            } else {
                None
            }
        })
        .inner
    }

    /// The parameters of `release` from the dialog's choices (`existing` when answering the folder-exists question).
    pub fn params(&self, existing: Option<Existing>) -> ReleaseParams {
        let default = self.view.as_ref().and_then(|v| v.folder.as_ref()).map(|f| f.to_string_lossy().into_owned());
        let folder = Some(self.folder.trim()).filter(|f| !f.is_empty() && Some(*f) != default.as_deref());
        ReleaseParams {
            rev: self.rev.clone(),
            folder: folder.map(str::to_string),
            accept: self.accept.then_some(Accept::Errors),
            provisional: self.view.as_ref().is_some_and(|v| v.provisional > 0).then_some(Provisional::Issue),
            existing,
            ..ReleaseParams::default()
        }
    }

    /// Whether Release can be pressed, and why not.
    pub fn blocked(&self) -> Option<String> {
        let v = self.view.as_ref()?;
        if self.rev.is_some() {
            return None;
        }
        if [0, 2].iter().any(|i| self.fields.get(*i).is_none_or(|f| f.trim().is_empty())) {
            return Some(ecad_electrical::releases::revisions::FILL_FIRST.into());
        }
        if v.errors > 0 && !self.accept {
            let n = if v.errors == 1 {
                tr!("history.release_dialog.n1_error").to_string()
            } else {
                tr!("history.release_dialog.errors_errors", errors = v.errors.to_string())
            };
            return Some(tr!("history.release_dialog.fix_the_error_or_tick_release", n = n.to_string()));
        }
        v.refusal.clone()
    }

    /// A check's tone: an error, a warning, or a note.
    fn tone(s: Severity) -> Tone {
        match s {
            Severity::Error => Tone::Error,
            Severity::Warning => Tone::Warning,
            Severity::Note => Tone::Neutral,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let mut out = None;
        let mut open = true;
        let Some(v) = self.view.clone() else {
            // The pre-release check's kept lists are still being built (issue 48).
            if self.error.is_some() {
                return None;
            }
            let window = egui::Window::new(tr!("history.release_dialog.pre_release_check"))
                .id(egui::Id::unique(RELEASE_ID))
                .collapsible(false)
                .default_width(size::DIALOG_M)
                .open(&mut open);
            crate::shell::hosted(window, self.host).show(ctx, |ui| prim::note(ui, crate::text::label(crate::checks::panel::RUNNING), Tone::Neutral));
            return (!open).then_some(Out::Close);
        };
        let title = match &self.rev {
            Some(r) => tr!("history.release_dialog.write_rev_r_s_folder", r = r.to_uppercase().to_string()),
            None => tr!("history.release_dialog.release_rev_rev", rev = v.rev.to_uppercase().to_string()),
        };
        let window = egui::Window::new(title)
            .id(egui::Id::unique(RELEASE_ID))
            .collapsible(false)
            .default_width(size::DIALOG_M)
            .min_width(size::DIALOG_M)
            .open(&mut open);
        crate::shell::hosted(window, self.host).show(ctx, |ui| {
            ui.style_mut().interaction.selectable_labels = false;
            ui.spacing_mut().item_spacing.y = space::XXS;
            // The revision fields: the pending row's, edited as in Revisions (one `revision`
            // each on leaving it); an issued row's, read only.
            let editable = self.rev.is_none() && !self.read_only;
            prim::PropertyGrid::new().show(ui, |g| {
                let texts = [tr!("history.release_dialog.rev"), tr!("history.release_dialog.date"), tr!("cables.editor.description")];
                for (i, label) in texts.into_iter().enumerate() {
                    if g.row(label, |ui| self.entry(ui, i, label, None, editable)) {
                        out = self.send(i).or(out.take());
                    }
                }
                let people = [tr!("history.release_dialog.drawn"), tr!("history.release_dialog.checked"), tr!("history.release_dialog.approved")];
                for (k, label) in people.into_iter().enumerate() {
                    let last = v.last.as_ref().and_then(|(rev, names)| Some((rev.as_str(), names.get(k)?.as_str())));
                    let last = last.filter(|(_, name)| !name.is_empty());
                    let asked = g.row(label, |ui| self.signed_row(ui, texts.len() + 2 * k, label, last, editable));
                    out = asked.or(out.take());
                }
                g.row(tr!("devices.renumber_dialog.folder"), |ui| {
                    crate::shell::pick::path_field(
                        ui,
                        &mut self.folder,
                        "ecad.release.folder",
                        crate::shell::pick::PathSpec::folder(crate::shell::pick::OUTPUTS),
                        None,
                    )
                });
                let writes: Vec<String> = v
                    .writes
                    .iter()
                    .filter(|(s, _)| s != "manifest")
                    .map(|(s, f)| if s == "book" || s == OTHER_REPORT { f.clone() } else { s.clone() })
                    .collect();
                let w = g.row(tr!("history.release_dialog.writes"), |ui| prim::body(ui, &writes.join(" \u{b7} "), true));
                prim::author_id(&w, "ecad.release.writes");
                out = g.row(tr!("shell.reports"), |ui| report_ticks(ui, &v.ticks, editable)).or(out.take());
            });
            // The next stage of the revision scheme, started at this issue (`P03` → `A`).
            if editable && let Some((next, same)) = v.next_stage.clone() {
                let mut on = self.fields.first().is_some_and(|r| r.trim() == next);
                let words = tr!("history.release_dialog.start_next_stage", next = next.to_string(), same = same.to_string());
                let r = ecad_widgets::control::switch_row(ui, &mut on, &words, true);
                prim::author_id(&r, "ecad.release.next_stage");
                if r.changed() {
                    let p = if on { RevisionParams { next_stage: Some(true), ..Default::default() } } else { RevisionParams::one("rev", Some(same)) };
                    out = ecad_engine::commands::line::<Revision>(&p).ok().map(Out::Run);
                }
            }
            // A quick fix to the newest issue (a text error): re-issued under its own number.
            if editable && let Some(last) = v.reissue.clone() {
                ui.horizontal_wrapped(|ui| {
                    prim::note(ui, &tr!("history.release_dialog.reissue_note", rev = last.to_string()), Tone::Neutral);
                    let b = ui.add(Button::new(&tr!("history.release_dialog.reissue", rev = last.to_string())).small());
                    prim::author_id(&b, "ecad.release.reissue");
                    if b.clicked() {
                        let p = ecad_engine::pages::commands::sheets::IssuerevisionParams { reissue: Some(true), ..Default::default() };
                        out = ecad_engine::commands::line::<ecad_engine::pages::commands::sheets::Issuerevision>(&p).ok().map(Out::Run);
                    }
                });
            }
            // A list the project gives none of, and why (`No terminal strips in this project.`). One
            // not ticked is seen above.
            for (slot, why) in v.not_included.iter().filter(|(_, why)| why != NOT_TICKED) {
                prim::note(ui, &format!("{slot}: {why}"), Tone::Neutral);
            }
            if let Some(w) = v.exists_words() {
                prim::note(ui, &w, Tone::Warning);
            }
            if let Some(w) = &v.warning {
                ui.horizontal_wrapped(|ui| {
                    prim::note(ui, w, Tone::Warning);
                    if let Some(last) = v.since.clone()
                        && ui
                            .add(Button::new(&tr!("history.release_dialog.write_rev_last_s_folder_again", last = last.to_string())).small())
                            .clicked()
                    {
                        out = Some(Out::WriteIssued(last));
                    }
                });
            }
            ui.add_space(space::S);
            prim::caption(ui, tr!("history.release_dialog.check_caption"));
            if let Some(said) = left_out_note(&v.left_out) {
                let r = ui.add(egui::Label::new(RichText::new(&said).small()).wrap());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
                prim::author_id(&r, LEFT_OUT);
            }
            if v.groups.is_empty() {
                prim::note(ui, crate::text::label(NOTHING_OPEN), Tone::Ok);
            }
            egui::ScrollArea::vertical().id_salt("ecad.release.rows").max_height(ROWS_HEIGHT).show(ui, |ui| {
                for (g, total, rows) in &v.groups {
                    let glyph = rows.first().map_or(Severity::Note, |(c, _)| c.severity());
                    let mut open = !self.collapsed.contains(g);
                    let title = format!("{} {}", severity_glyph(glyph), g.words());
                    let count = total.to_string();
                    let id = format!("ecad.release.group.{}", g.id());
                    if prim::SectionHeader::new(&mut open, &title).summary(&count).author_id(&id).show(ui).clicked() {
                        if open {
                            self.collapsed.remove(g);
                        } else {
                            self.collapsed.insert(*g);
                        }
                    }
                    if !open {
                        continue;
                    }
                    if *g == Group::Provisional && self.rev.is_none() && v.provisional > 0 && !self.read_only {
                        let r = ui.add(Button::new(tr!("history.release_dialog.finalise_numbering_now")).small());
                        prim::author_id(&r, "ecad.release.finalise");
                        if r.clicked() {
                            out = Some(Out::Finalise);
                        }
                    }
                    if *g == Group::Parts {
                        let r = ui.add(Button::new(tr!("history.release_dialog.show_in_reports")).small());
                        prim::author_id(&r, "ecad.release.reports");
                        if r.clicked() {
                            out = Some(Out::ShowReports);
                        }
                    }
                    for (i, (c, place)) in rows.iter().take(ROWS_SHOWN).enumerate() {
                        let text = format!("{} {:<34} {:<9} {}", severity_glyph(c.severity()), c.kind.words(), place, c.which());
                        let ink = ecad_widgets::color(Self::tone(c.severity()).text());
                        let r = ui
                            .add(egui::Label::new(RichText::new(&text).monospace().color(ink)).sense(egui::Sense::click()))
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
                        prim::author_id(&r, &format!("ecad.release.row.{}.{i}", g.id()));
                        if r.on_hover_text(tr!("history.release_dialog.show_it_its_page_centred_with")).clicked() && c.page.is_some() {
                            out = Some(Out::GoTo(Box::new(c.clone())));
                        }
                    }
                    if *total > ROWS_SHOWN
                        && ui
                            .add(
                                Button::new(&tr!("history.release_dialog.show_all_total_in_checks", total = total.to_string()))
                                    .kind(Kind::Quiet)
                                    .small(),
                            )
                            .clicked()
                    {
                        out = Some(Out::ShowChecks);
                    }
                }
            });
            if self.rev.is_none() && v.errors > 0 {
                let n = if v.errors == 1 {
                    tr!("history.release_dialog.n1_error").to_string()
                } else {
                    tr!("history.release_dialog.errors_errors", errors = v.errors.to_string())
                };
                let them = if v.errors == 1 { tr!("history.release_dialog.it_is") } else { tr!("history.release_dialog.they_are") };
                let label = tr!("history.release_dialog.release_with_n_them_listed_in", n = n.to_string(), them = them.to_string());
                let accept = prim::Checkbox::new(&mut self.accept, &label).show(ui);
                prim::author_id(&accept, "ecad.release.accept");
            }
            if let Some(e) = &self.error {
                prim::note(ui, e, Tone::Error);
            }
            // The folder exists.
            if let Some(q) = self.exists.clone() {
                ui.separator();
                let ask = prim::body(ui, &q, false);
                prim::author_id(&ask, "ecad.release.exists");
                ui.horizontal(|ui| {
                    for (label, e) in [
                        (tr!("history.release_dialog.add_missing_files"), Existing::AddMissing),
                        (tr!("history.release_dialog.replace"), Existing::Replace),
                        (tr!("history.release_dialog.keep_both"), Existing::KeepBoth),
                    ] {
                        let b = ui.add(Button::new(label));
                        prim::author_id(&b, &format!("ecad.release.exists.{}", ecad_model::Word::word(e)));
                        if b.clicked() {
                            out = Some(Out::Release(self.params(Some(e))));
                        }
                    }
                    let cancel = ui.add(Button::new(tr!("agent.undo_session.cancel")).kind(Kind::Quiet));
                    prim::author_id(&cancel, "ecad.release.exists.cancel");
                    if cancel.clicked() {
                        self.exists = None;
                    }
                });
            }
            // Why Release is greyed, in words, with its way out beside it.
            let blocked = self.blocked().filter(|_| self.exists.is_none());
            if let Some(why) = &blocked {
                let r = prim::note(ui, why, Tone::Warning);
                prim::author_id(&r, "ecad.release.why");
                self.why_room = self.why_room.max(r.rect.height());
            } else if self.why_room > 0.0 {
                ui.add_space(self.why_room + ui.spacing().item_spacing.y);
            }
            ui.add_space(space::S);
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), size::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = match (&self.rev, v.provisional) {
                    (Some(r), _) => tr!("history.release_dialog.write_rev_r_s_folder_2", r = r.to_string()),
                    (None, 0) => tr!("history.release_dialog.release_rev_rev_2", rev = v.rev.to_string()),
                    (None, n) => tr!("history.release_dialog.release_rev_rev_n_provisional", rev = v.rev.to_string(), n = n.to_string()),
                };
                let why = blocked.as_deref().or(self.exists.as_ref().map(|_| tr!("history.release_dialog.answer_the_question_about_the_folder")));
                if action(ui, &label, Kind::Primary, "ecad.release.go", why).clicked() {
                    out = Some(Out::Release(self.params(None)));
                }
                if action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.release.cancel", None).clicked()
                    || crate::shell::keys::escape_pressed(ui.ctx())
                {
                    out = Some(Out::Close);
                }
                if self.rev.is_none()
                    && v.refusal.as_deref() == Some(ecad_electrical::releases::release::NEEDS_FILE)
                    && action(ui, tr!("history.panel.save_as"), Kind::Secondary, "ecad.release.saveas", None).clicked()
                {
                    out = Some(Out::SaveAs);
                }
            });
        });
        if !open {
            out = Some(Out::Close);
        }
        out
    }
}

/// The line that says what the check leaves out.
pub(crate) const LEFT_OUT: &str = "ecad.release.left_out";

/// What the check leaves out by choice: `Not listed: 3 rows ignored; 2 checks off (Open end, Fill)`. The release's
/// record keeps it.
fn left_out_note(left: &ecad_model::document::project::ChecksLeftOut) -> Option<String> {
    let ignored = (left.ignored > 0).then(|| tr!("history.release_dialog.rows_ignored", n = u64::from(left.ignored)));
    let off = (!left.off.is_empty()).then(|| {
        let names: Vec<String> = left.off.iter().map(|k| crate::checks::kind_words(*k)).collect();
        format!("{} ({})", tr!("history.release_dialog.checks_off", n = left.off.len() as u64), names.join(", "))
    });
    let potentials = (!left.potentials.is_empty()).then(|| {
        let names: Vec<&str> = left.potentials.iter().map(|p| p.as_str()).collect();
        format!("{} ({})", tr!("history.release_dialog.potentials_not_checked", n = names.len() as u64), names.join(", "))
    });
    let said: Vec<String> = ignored.into_iter().chain(off).chain(potentials).collect();
    (!said.is_empty()).then(|| tr!("history.release_dialog.not_listed", what = said.join("; ")))
}

/// The height of the check's rows.
const ROWS_HEIGHT: f32 = size::DIALOG_S - size::ROW_GROUP * 2.0;

/// The project's reports, each ticked while a release writes it. Returns the command that stores a changed tick.
fn report_ticks(ui: &mut egui::Ui, ticks: &[ReportTick], editable: bool) -> Option<Out> {
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::M;
        for t in ticks {
            let mut on = t.on;
            let r = ui.add_enabled_ui(editable, |ui| prim::Checkbox::new(&mut on, crate::text::label(&t.name)).show(ui)).inner;
            prim::author_id(&r, &format!("ecad.release.report.{}", t.report.hex()));
            if r.changed() {
                let p = ReportParams { report: Some(t.report.hex()), release: Some(on), ..ReportParams::default() };
                out = ecad_engine::commands::line::<ReportCmd>(&p).ok().map(Out::Run);
            }
            if !t.why_not.is_empty() {
                r.on_hover_text(crate::text::label(t.why_not));
            }
        }
    });
    out
}

/// The glyph shown before a check row and its group: ● error, ▲ warning, · info.
fn severity_glyph(s: Severity) -> &'static str {
    match s {
        Severity::Error => "\u{25cf}",
        Severity::Warning => "\u{25b2}",
        Severity::Note => "\u{b7}",
    }
}

/// Open `folder` in the system's file manager (the host's).
///
/// # Errors
/// The file manager could not be started.
pub(crate) fn open_folder(folder: &std::path::Path) -> Result<(), AppError> {
    (crate::shell::host::host().open_folder)(folder).map_err(|e| AppError::refused(format!("Could not open {}: {e}", folder.display())))
}

/// The folders of issued rows, resolved against the project, and whether each exists.
pub(crate) fn fill_folders(rows: &mut [crate::settings::sheets::RevRow], p: &ecad_engine::Project) {
    for r in rows {
        r.folder = r.released.as_deref().and_then(|v| ecad_engine::releases::release::from_recorded(p, v));
        r.folder_exists = r.folder.as_deref().is_some_and(ecad_engine::releases::release::has_manifest);
    }
}

/// The badge of the Project panel's Release button: errors (red), else warnings,
/// from the counts the kept Checks list keeps (O(1); no row is counted again);
/// `None` when the Checks have not been kept yet (nothing is built for it).
pub(crate) fn badge(p: &ecad_engine::Project) -> Option<(usize, usize)> {
    let (e, w, _) = p.kept_checks()?.counts();
    Some((e, w))
}
