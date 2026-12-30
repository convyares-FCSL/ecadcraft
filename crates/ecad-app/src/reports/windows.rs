//! Reports, Print Book and Release.

use crate::AppError;
use crate::shell;
use crate::shell::app::*;
use ecad_electrical::language::{Language, Prints};
use ecad_engine::reports::commands::{Printbook, PrintbookReply};
use ecad_model::PageId;
use ecad_text_macros::tr;
use eframe::egui::{self};

impl App {
    /// Open Reports and show it: in Devices ▸ Parts list, or beside the page when Draw's companion is open.
    pub fn reports_view(&mut self) {
        self.open_reports();
        self.shell.lists = shell::ListsView::Reports;
        if let Some(r) = &mut self.dialogs.reports {
            r.list.parts.show_list(false);
        }
        if !(self.shell.state.workspace == shell::Workspace::Draw && self.shell.state.companion.is_some()) {
            self.show_list(shell::ListsView::Reports);
        }
    }

    /// Show Calculations ▸ Power with source device `c`'s row selected, or Calculations ▸ Heat with
    /// enclosure `e`'s card selected.
    pub fn show_power(&mut self, c: Option<ecad_model::DeviceId>, e: Option<ecad_model::EnclosureId>) {
        self.open_reports();
        self.show_list(shell::ListsView::Power);
        if e.is_some() {
            self.shell.state.set_tab(shell::Tab::Heat);
        }
        // Bring the rows up to date first, so the row to select is there.
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.power_shown = true;
        }
        self.refresh_reports();
        if let Some(r) = self.dialogs.reports.as_mut() {
            if let Some(c) = c {
                r.power.select_device(c);
            }
            if let Some(e) = e {
                r.power.select_enclosure(e);
            }
        }
    }

    /// Show Release on `tab`: Print Book's choices are Release ▸ Publish, the release Release ▸ Revisions.
    pub fn release_view(&mut self, tab: shell::ReleaseTab) {
        self.shell.release = tab;
        self.set_workspace(shell::Workspace::Release);
        self.shell.state.set_tab(match tab {
            shell::ReleaseTab::Publish => shell::Tab::Publish,
            shell::ReleaseTab::Revisions => shell::Tab::Revisions,
        });
    }

    pub fn open_reports(&mut self) {
        if self.dialogs.reports.is_none() {
            let stem = self.report_stem();
            let mut r = crate::reports::panel::Reports::default();
            r.stem = stem;
            self.dialogs.reports = Some(r);
        }
    }

    /// Open the Print Book dialog, scoped to `folder` when given. The PDF file starts as
    /// `<project folder>/export/<output name>.pdf`, and Publish's DXF folder, while empty, as
    /// `<project folder>/export/DXF` (under the folder for new projects while the project has no file).
    pub fn open_print_book(&mut self, folder: Option<ecad_model::FolderId>) {
        let Some(p) = self.project.clone() else { return };
        let (folders, pdf, dxf, stem) = p
            .read(&mut self.cad.session, |p, _| {
                let doc = p.ledger.document();
                let folders =
                    doc.folders().keys().map(|f| (*f, ecad_electrical::releases::revisions::folder_path(doc, Some(*f)))).collect::<Vec<_>>();
                (folders, ecad_engine::export::pdf_path(p), ecad_engine::export::dxf_folder(p), ecad_engine::export::output_stem(p))
            })
            .unwrap_or_default();
        let chosen = folder.and_then(|f| folders.iter().position(|(h, _)| *h == f));
        let sep = std::path::MAIN_SEPARATOR;
        let out = ecad_engine::export::OUTPUT_DIR;
        let path = pdf.map_or_else(|| self.in_default_folder(&format!("{out}{sep}{stem}.pdf")), |f| f.to_string_lossy().into_owned());
        if self.publish.dxf_folder.trim().is_empty() {
            let dxf_dir = ecad_engine::export::DXF_DIR;
            self.publish.dxf_folder =
                dxf.map_or_else(|| self.in_default_folder(&format!("{out}{sep}{dxf_dir}")), |f| f.to_string_lossy().into_owned());
        }
        self.dialogs.print_book = Some(crate::reports::panel::PrintBook {
            scope: if chosen.is_some() { crate::reports::panel::ScopeKind::Folder } else { crate::reports::panel::ScopeKind::All },
            folders,
            folder: chosen.unwrap_or(0),
            path,
            mono: true,
            lineweights: true,
            regular_text: self.shell.state.print_regular_text,
            ..crate::reports::panel::PrintBook::default()
        });
    }

    /// Bring the lists shown up to date with the project. The report models are worked out on the background pool: until
    /// they first are the window says "Running…", and after an edit it shows the lists as they were until then.
    pub fn refresh_reports(&mut self) {
        let serial = self.seen.project_serial;
        let writable = !self.header().read_only;
        if let (Some(r), Some(p)) = (&mut self.dialogs.reports, self.project.clone()) {
            r.writable = writable;
            let inline = self.builds_inline;
            let _ = p.configure(&mut self.cad.session, |p| {
                p.warm.inline = inline;
                let checks = p.pump_checks();
                let current = p.pump_reports();
                r.building = !checks || p.last_reports().is_none();
                r.sync_plc(serial, p);
                if checks {
                    r.sync(serial, p);
                }
                if current {
                    r.sync_reports(serial, p);
                }
            });
        }
    }

    /// The Reports window and the Print Book dialog.
    pub(crate) fn report_windows(&mut self, ctx: &egui::Context) {
        if let Some(p) = self.project.clone()
            && p.is_attached(&self.cad.session)
            && p.configure(&mut self.cad.session, |p| std::mem::take(&mut p.asks.open_reports)).unwrap_or(false)
        {
            self.reports_view();
        }
        self.refresh_reports();
        let out = self.dialogs.reports.as_mut().filter(|r| !r.hidden).and_then(|r| r.show(ctx));
        match out {
            Some(crate::reports::panel::Out::Close) => self.dialogs.reports = None,
            Some(crate::reports::panel::Out::Export(path)) => self.export_report(&path),
            Some(crate::reports::panel::Out::Run(line)) => {
                let refusal = self.run_line(&line);
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.ran(refusal);
                }
            }
            Some(crate::reports::panel::Out::GotoAt(page, at)) => self.goto_place(page, at),
            Some(crate::reports::panel::Out::JoinEnd(open)) => self.join_open_end(open),
            Some(crate::reports::panel::Out::Copied(cells)) => self.terminals_copied(cells),
            Some(crate::reports::panel::Out::Terminals(strip, run, at)) => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.strip_list.pick(vec![strip]);
                    r.strips_focus = false;
                }
                // Its menu is drawn with the ribbon of Terminals.
                if run == crate::commands::ribbon::TerminalsRun::Accessory {
                    self.show_list(shell::ListsView::TerminalBlocks);
                }
                self.terminals_menu_run(run, at);
            }
            // Double-clicking a cable shows its cores.
            Some(crate::reports::panel::Out::Select(crate::reports::panel::Tab::Cables, i))
                if self.dialogs.reports.as_ref().is_some_and(|r| r.cores_of.is_none()) =>
            {
                self.show_cores_of_row(i)
            }
            Some(crate::reports::panel::Out::Goto(tab, i) | crate::reports::panel::Out::Select(tab, i)) => self.goto_report_row(tab, i),
            None => {}
        }
        self.bom_setup_window(ctx);
        self.print_window(ctx);
        self.release_window(ctx);
    }

    /// The BOM setup dialog, and what its buttons do.
    fn bom_setup_window(&mut self, ctx: &egui::Context) {
        let out = self.dialogs.reports.as_mut().and_then(|r| r.setup.as_mut()).and_then(|d| d.show(ctx));
        let refusal = match out {
            None => return,
            Some(crate::reports::bom_setup::Out::Cancel) => None,
            Some(crate::reports::bom_setup::Out::Run(line)) => self.run_line(&line),
        };
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.setup = None;
            r.note = refusal;
        }
    }

    /// Write the Reports tab as shown to `path`: an Excel workbook by its name, else CSV.
    pub fn export_report(&mut self, path: &str) {
        let path = self.report_path(path);
        let project = self.project.clone();
        let lang = project.and_then(|p| p.read(&mut self.cad.session, |p, _| Language::of(p.ledger.document())).ok()).unwrap_or_default();
        let Some(r) = &mut self.dialogs.reports else { return };
        let t = r.shown_table();
        let (rows, flagged) = (t.rows.len(), t.flagged());
        let (t, name) = (lang.table(t), r.tab.label());
        let write = |path: String| {
            let bytes = if ecad_electrical::reports::is_excel(&path) {
                ecad_electrical::lists::xlsx::write(&[t.sheet(name)]).map_err(AppError::from)?
            } else {
                ecad_electrical::reports::csv(&t, true).into_bytes()
            };
            ecad_engine::export::printbook::write_file(&path, &bytes).map(|()| path).map_err(AppError::from)
        };
        match path.and_then(write) {
            Ok(path) => {
                let marked = if flagged == 1 {
                    tr!("reports.windows.n1_cell_marked").to_string()
                } else {
                    tr!("reports.windows.flagged_cells_marked", flagged = flagged.to_string())
                };
                let m = tr!(
                    "reports.windows.wrote_count_rows_to_path_marked",
                    count = rows.to_string(),
                    path = path.to_string(),
                    marked = marked.to_string()
                );
                r.note = Some(m.clone());
                r.export = None;
                self.cad.session.echo(m);
            }
            Err(e) => r.note = Some(e.to_string()),
        }
    }

    /// Show the core list of the cable on shown row `i` of the Cables tab.
    fn show_cores_of_row(&mut self, i: usize) {
        let Some(k) = self.dialogs.reports.as_ref().and_then(|r| r.row_index(i)) else { return };
        let Some(p) = self.project.clone() else { return };
        let cable = p.configure(&mut self.cad.session, |p| p.reports().cables().get(k).map(|c| c.cable)).ok().flatten();
        if let (Some(r), Some(c)) = (&mut self.dialogs.reports, cable) {
            r.cores_of = Some(c);
        }
    }

    /// Terminals ▸ Strips with `strip` selected: its plan under the list (Properties' **Show plan**).
    pub fn show_plan(&mut self, strip: Option<ecad_model::DeviceId>) {
        self.open_reports();
        self.show_list(shell::ListsView::TerminalBlocks);
        if let Some(r) = &mut self.dialogs.reports {
            r.tab = crate::reports::panel::Tab::TerminalBlocks;
            // Terminals ▸ Strips shows the strip its list has selected (the first when none is).
            r.strip_list.pick(strip.into_iter().collect());
            r.strip = strip;
            r.cores_of = None;
            r.invalidate();
        }
    }

    /// Wiring ▸ Cables with `cable` selected: its cores in the Cores panel (Properties' **Show cores**).
    pub fn show_cores(&mut self, cable: ecad_model::CableId) {
        self.show_cable_rows(vec![cable]);
    }

    /// Wiring ▸ Cables with the rows of `cables` picked.
    pub(crate) fn show_cable_rows(&mut self, cables: Vec<ecad_model::CableId>) {
        self.open_reports();
        self.show_list(shell::ListsView::Cables);
        if let Some(r) = &mut self.dialogs.reports {
            r.cables.pending_select = cables;
            r.invalidate();
        }
    }

    /// Wiring ▸ Wires with `wire`'s row picked.
    pub(crate) fn show_wire_row(&mut self, wire: ecad_model::WireId) {
        self.show_wire_rows(vec![wire]);
    }

    /// Wiring ▸ Wires with the rows of `wires` picked.
    pub(crate) fn show_wire_rows(&mut self, wires: Vec<ecad_model::WireId>) {
        self.open_reports();
        self.show_list(shell::ListsView::Wires);
        if let Some(r) = &mut self.dialogs.reports {
            r.by_type = false;
            r.wires.pending_select = wires;
            r.invalidate();
        }
    }

    /// The Parts list with the row of `part` picked: its Manufacturer Part No and its manufacturer.
    pub(crate) fn show_part_row(&mut self, part: (String, String)) {
        if let Some(p) = self.show_parts(false) {
            p.wanted = Some(part);
        }
    }

    /// The Parts list, or the Purchase list, read again.
    pub(crate) fn show_parts(&mut self, purchase: bool) -> Option<&mut crate::reports::list::PartsTable> {
        self.open_reports();
        self.show_list(if purchase { shell::ListsView::PurchaseList } else { shell::ListsView::Reports });
        let r = self.dialogs.reports.as_mut()?;
        r.tab = crate::reports::panel::Tab::Bom;
        r.cores_of = None;
        r.list.parts.show_list(purchase);
        r.invalidate();
        Some(&mut r.list.parts)
    }

    /// Go to a Reports row: a BOM row's first device's main symbol, a wire's first route, a
    /// cable's label box, a terminal. Nothing is recorded.
    pub fn goto_report_row(&mut self, tab: crate::reports::panel::Tab, i: usize) {
        enum To {
            Symbol(ecad_model::RepresentationId),
            Place(PageId, ecad_model::Pt),
        }
        let Some(k) = self.dialogs.reports.as_ref().and_then(|r| r.row_index(i)) else { return };
        let Some(p) = self.project.clone() else { return };
        let device = self.dialogs.reports.as_ref().and_then(|r| r.list.parts.rows().get(k)?.devices.first().copied());
        let connection_point = self.dialogs.reports.as_ref().and_then(|r| r.gos.get(k).copied().flatten());
        let cores = self.dialogs.reports.as_ref().is_some_and(|r| r.cores_of.is_some());
        let types = self.dialogs.reports.as_ref().is_some_and(|r| r.by_type);
        let to = p
            .configure(&mut self.cad.session, |p| {
                let o = p.reports();
                match tab {
                    crate::reports::panel::Tab::Bom => o.device(device?).and_then(|d| d.goto).map(|(rep, _, _)| To::Symbol(rep)),
                    // A type's row is many wires.
                    crate::reports::panel::Tab::Wires if types => None,
                    crate::reports::panel::Tab::Wires => o.wires().get(k).and_then(|w| w.go).map(|(pg, at)| To::Place(pg, at)),
                    crate::reports::panel::Tab::Cables if cores => None,
                    crate::reports::panel::Tab::Cables => o.cables().get(k).and_then(|c| c.go).map(|(pg, at)| To::Place(pg, at)),
                    crate::reports::panel::Tab::TerminalBlocks => connection_point.map(|(pg, at)| To::Place(pg, at)),
                }
            })
            .ok()
            .flatten();
        match to {
            Some(To::Symbol(rep)) => {
                let _ = self.goto_symbol(rep);
            }
            Some(To::Place(page, at)) => self.goto_place(page, at),
            None => {}
        }
    }

    /// The Release badge: counted again only when the kept Checks or report models change.
    pub(crate) fn release_badge(&mut self) -> Option<(String, Option<(usize, usize)>)> {
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| {
            (ecad_electrical::releases::revisions::pending_rev(p.ledger.document()), crate::history::release_dialog::badge(p))
        })
        .ok()
    }

    /// Open the Release dialog: the pending revision, or `rev` written again.
    pub fn open_release(&mut self, rev: Option<String>) {
        let read_only = self.header().read_only;
        self.dialogs.release = Some(crate::history::release_dialog::ReleaseDialog::new(rev, read_only));
        self.refresh_release();
    }

    /// Take the dialog's view again when the project, its kept Checks or the tick changed.
    pub fn refresh_release(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let Some(d) = &self.dialogs.release else { return };
        let (rev, accept, key) = (d.rev.clone(), d.accept, d.key);
        let (inline, jobs, asked) = (self.builds_inline, &mut self.release_build, &mut self.release_asked);
        let r = p.configure(&mut self.cad.session, |p| {
            // The kept Checks and report models the pending view reads are built on the
            // background pool; the dialog says "Running…" until they are (issue 48).
            p.warm.inline = inline;
            if rev.is_none() && !(p.pump_checks() & p.pump_reports()) {
                return Ok(None);
            }
            // An issued revision's view is built once (its state never changes); the pending one
            // again only when what it shows can differ (`release::dialog_key`).
            if key.is_some() && (rev.is_some() || key == ecad_engine::releases::release::dialog_key(p, accept)) {
                return Ok(None);
            }
            // The view is built on the background pool: the pending revision's tens of thousands
            // of rows are sorted and grouped there (only the shown rows are worded, when the
            // result lands); an issued revision's report models and check are worked out from a
            // copy of its state (seconds on a large project). The dialog says "Running…" until
            // the first view lands, and keeps the last one meanwhile after that; a result for
            // another rev, tick or state is dropped.
            let key_now =
                |p: &ecad_engine::Project| if rev.is_some() { 0 } else { ecad_engine::releases::release::dialog_key(p, accept).unwrap_or(0) };
            if !inline {
                let now = p.at();
                for (r, a, v) in jobs.take(now).into_iter().flatten() {
                    if r == rev && a == accept {
                        return Ok(Some((v.finish(p.ledger.document()), key_now(p))));
                    }
                }
                if asked.as_ref().is_some_and(|(r, a, at)| *r == rev && *a == accept && *at == now) && jobs.running() > 0 {
                    return Ok(None);
                }
                let prepared = ecad_engine::releases::release::prepare(p, rev.as_deref(), accept, crate::history::release_dialog::ROWS_SHOWN)?;
                let r = rev.clone();
                jobs.spawn(now, move || (r, accept, prepared()));
                *asked = Some((rev.clone(), accept, now));
                return Ok(None);
            }
            let v = ecad_engine::releases::release::prepare(p, rev.as_deref(), accept, crate::history::release_dialog::ROWS_SHOWN)?();
            // The kept lists exist now: the key is read after the view built them.
            Ok::<_, ecad_engine::ProjectError>(Some((v.finish(p.ledger.document()), key_now(p))))
        });
        match r {
            Ok(Ok(Some((v, k)))) => {
                if let Some(d) = &mut self.dialogs.release {
                    d.set_view(v, k);
                }
            }
            Ok(Ok(None)) => {}
            Ok(Err(e)) | Err(e) => {
                if let Some(d) = &mut self.dialogs.release {
                    d.error = Some(e.to_string());
                }
            }
        }
    }

    /// Release with the dialog's choices: `release` through the command path. A folder that
    /// exists asks the folder-exists question; anything else refused stays in the dialog with its way out.
    pub fn release_from_dialog(
        &mut self, params: ecad_engine::releases::commands::ReleaseParams,
    ) -> Result<ecad_engine::releases::commands::ReleaseReply, AppError> {
        let r = self.call::<ecad_engine::releases::commands::Release>(params);
        match &r {
            Ok(_) => {
                // The command echoed what it wrote.
                self.dialogs.release = None;
                if self.dialogs.revisions.is_some() {
                    self.open_revisions();
                }
            }
            Err(e) => {
                if let Some(d) = &mut self.dialogs.release {
                    if matches!(e, ecad_electrical::CmdError::FolderExists(_)) {
                        d.exists = Some(e.to_string());
                        d.error = None;
                    } else {
                        d.exists = None;
                        d.error = Some(e.to_string());
                    }
                }
            }
        }
        r.map_err(AppError::from)
    }

    /// The Release dialog, live while open.
    fn release_window(&mut self, ctx: &egui::Context) {
        if self.dialogs.release.as_ref().is_none_or(|d| d.hidden) {
            return;
        }
        self.refresh_release();
        // Frames come while a view is being worked out.
        if self.release_build.running() > 0 || self.dialogs.release.as_ref().is_some_and(|d| d.view.is_none() && d.error.is_none()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let answer = self.dialogs.release.as_mut().and_then(|d| d.show(ctx));
        match answer {
            Some(crate::history::release_dialog::Out::Run(line)) => {
                let e = self.run_line(&line);
                if let Some(d) = &mut self.dialogs.release {
                    d.error = e;
                }
            }
            Some(crate::history::release_dialog::Out::Release(params)) => {
                let _ = self.release_from_dialog(params);
            }
            Some(crate::history::release_dialog::Out::GoTo(c)) => {
                let _ = self.goto_check(&c);
            }
            Some(crate::history::release_dialog::Out::ShowReports) => {
                self.reports_view();
                if let Some(r) = &mut self.dialogs.reports {
                    r.tab = crate::reports::panel::Tab::Bom;
                    r.only_flagged = true;
                    r.invalidate();
                }
            }
            Some(crate::history::release_dialog::Out::Finalise) => self.open_renumber(true, false, None),
            Some(crate::history::release_dialog::Out::ShowChecks) => self.panel.tab = crate::pages::project_panel::Tab::Checks,
            Some(crate::history::release_dialog::Out::SaveAs) => self.request_save_as(),
            Some(crate::history::release_dialog::Out::WriteIssued(rev)) => {
                self.open_release(Some(rev));
                self.release_view(shell::ReleaseTab::Revisions);
            }
            Some(crate::history::release_dialog::Out::Close) => self.dialogs.release = None,
            None => {}
        }
    }

    /// Print with the dialog's choices (Print): `printbook` through the command path.
    pub fn print_from_dialog(&mut self) -> Result<PrintbookReply, AppError> {
        let Some(d) = self.dialogs.print_book.clone() else { return Err(AppError::refused("Print Book is not open")) };
        let mut params = self.publish_print_params(&d);
        params.path = Some(self.report_path(&d.path)?);
        let r = self.call::<Printbook>(params).map_err(|e| e.to_string());
        match &r {
            // Publish keeps its choices and file name; the floating dialog closes.
            Ok(_) if d.hidden => {
                if let Some(d) = &mut self.dialogs.print_book {
                    d.error = None;
                }
            }
            Ok(_) => self.dialogs.print_book = None,
            Err(e) => {
                if let Some(d) = &mut self.dialogs.print_book {
                    d.error = Some(e.clone());
                }
            }
        }
        r.map_err(AppError::refused)
    }

    /// The Print Book dialog: live counts, then `printbook` on Print.
    fn print_window(&mut self, ctx: &egui::Context) {
        let Some(d) = self.dialogs.print_book.as_ref().filter(|d| !d.hidden) else { return };
        let scope = match d.scope {
            crate::reports::panel::ScopeKind::All => ecad_engine::export::printbook::Scope::All,
            crate::reports::panel::ScopeKind::Folder => match d.folders.get(d.folder).map(|f| f.0) {
                Some(f) => ecad_engine::export::printbook::Scope::Folder(f),
                None => ecad_engine::export::printbook::Scope::All,
            },
            crate::reports::panel::ScopeKind::Pages => ecad_engine::export::printbook::Scope::Pages(d.pages.clone()),
        };
        if let Some(p) = self.project.clone()
            && let Ok((sheets, unknown, flagged)) = p.configure(&mut self.cad.session, |p| ecad_engine::export::printbook::count(p, &scope))
            && let Some(d) = &mut self.dialogs.print_book
        {
            d.sheets = sheets;
            d.unknown = unknown;
            d.flagged = flagged;
        }
        if let Some(p) = self.project.clone()
            && let Ok(notes) = p.configure(&mut self.cad.session, |p| ecad_engine::export::printbook::notes(p, &scope))
            && let Some(d) = &mut self.dialogs.print_book
        {
            d.notes = notes;
        }
        let answer = self.dialogs.print_book.as_mut().and_then(|d| d.show(ctx));
        match answer {
            Some(true) => {
                let _ = self.print_from_dialog();
            }
            Some(false) => self.dialogs.print_book = None,
            None => {}
        }
    }
}
