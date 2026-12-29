//! What the app runs: command lines, tools, the Project panel's, history's and
//! debugger's actions, branch and merge questions, Renumber, and going to places in the drawing.

use crate::AppError;
use crate::shell::app::*;
use crate::{developer, settings, shell};
use ecad_electrical::pages::commands::{folders, page_edits, page_types, props};
use ecad_engine::pages::commands::duplicate::{Duplicatepage, DuplicatepageParams};
use ecad_engine::pages::commands::page_types::{Deletepage, DeletepageParams};
use ecad_engine::pages::commands::pages::{Newpage, NewpageParams};
use ecad_model::PageId;
use ecad_text_macros::tr;
use eframe::egui::{self};
use serde_json::json;

impl App {
    /// Run one whole command line, as typed in the banner's field: `name {json}` runs an ECAD or a
    /// drawing command with parameters; anything else is read like a script line (spaces separate
    /// inputs). Returns the error, which is also echoed at the command line.
    ///
    /// Spaces are inputs: a trailing space is an Enter (`line 0,0 10,0 ` ends LINE), and while a
    /// command is running an empty line is an Enter too. Only leading spaces before a new command
    /// are dropped.
    ///
    /// A line still holding a `<placeholder>` of a template put there by a tool
    /// is refused, so a template is never run with its placeholders.
    pub fn submit_command(&mut self, text: &str) -> Option<String> {
        let running = self.cad.session.running.is_some();
        let text = if running { text } else { text.trim_start() };
        if text.is_empty() && !running {
            return None;
        }
        if self.command.hint.is_some() {
            let left = crate::commands::tools::placeholders(text);
            if !left.is_empty() {
                let e = tr!("commands.run.replace_the_placeholders_first_left", left = left.join(", ").to_string());
                self.cad.session.echo(e.clone());
                return Some(e);
            }
        }
        let r = self.run_line(text);
        if r.is_none() {
            self.command.hint = None;
        }
        r
    }

    /// Run one command line through the command path, as the command field does.
    pub(crate) fn run_line(&mut self, text: &str) -> Option<String> {
        self.cad.session.echo(tr!("commands.run.command_text", text = text.to_string()));
        let r = self.cad.cmdline(text);
        if let Some(e) = &r {
            self.note_error(text.split_whitespace().next(), e);
        }
        self.after_logic();
        r
    }

    /// [`App::run_line`] with its refusal as its type: the command's own (a taken tag, a release
    /// folder that is there, provisional items) when it said one, else the session's words.
    pub(crate) fn run_line_refusal(&mut self, text: &str) -> Option<AppError> {
        let _ = ecad_engine::commands::take_refusal(&mut self.cad.session);
        let words = self.run_line(text)?;
        Some(ecad_engine::commands::take_refusal(&mut self.cad.session).map_or_else(|| AppError::refused(words), AppError::from))
    }

    /// [`App::run_typed`] with its refusal as its type ([`App::run_line_refusal`]).
    pub(crate) fn run_typed_refusal<C: ecad_electrical::commands::request::Request>(&mut self, params: &C::Params) -> Option<AppError> {
        match ecad_engine::commands::line::<C>(params) {
            Ok(line) => self.run_line_refusal(&line),
            Err(e) => Some(e.into()),
        }
    }

    /// Run command `C` with `params` as one command line (`name {json}`), as [`App::run_line`] does
    /// (echoed, the app refreshed after): its refusal, or none.
    pub(crate) fn run_typed<C: ecad_electrical::commands::request::Request>(&mut self, params: &C::Params) -> Option<String> {
        match ecad_engine::commands::line::<C>(params) {
            Ok(line) => self.run_line(&line),
            Err(e) => Some(e.to_string()),
        }
    }

    /// What to fill in for the template in the command field, if one was put there.
    pub fn command_hint(&self) -> Option<&str> {
        self.command.hint
    }

    /// Act on a tool (see [`super::tools`]): start its command's interactive
    /// form (as typing its bare name does; the Command field is cleared and the drawing gets the
    /// keyboard, so the next key answers the prompt), run its command through the command line
    /// (the same path as typing it), or put its template in the command field. The selection is
    /// left as it is. A command waiting at a prompt is cancelled first, as the tool strip's
    /// buttons do, so the tool's line is never taken as prompt input.
    ///
    /// # Errors
    /// An unknown tool, or the command's own refusal (also echoed at the command line).
    pub fn tool(&mut self, id: &str) -> Result<(), AppError> {
        let Some(tool) = crate::commands::tools::find(id) else {
            let e = tr!("commands.run.unknown_ecad_tool_id", id = id.to_string());
            self.cad.session.echo(e.clone());
            return Err(AppError::refused(e));
        };
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        match tool.kind {
            crate::commands::tools::Kind::Start(command) => {
                self.command.text.clear();
                self.command.hint = None;
                self.command.focus_drawing = true;
                let r = self.cad.session.start(command).map_err(|e| e.to_string());
                if let Err(e) = &r {
                    self.cad.session.echo(e.clone());
                }
                self.after_logic();
                r.map_err(AppError::refused)
            }
            // A template waiting in the command field keeps its note and its placeholder check.
            crate::commands::tools::Kind::Run(line) => match self.run_line(line) {
                None => Ok(()),
                Some(e) => Err(AppError::refused(e)),
            },
            crate::commands::tools::Kind::Search => {
                self.search.toggle();
                Ok(())
            }
            crate::commands::tools::Kind::Template => {
                let picked = self.picked();
                let (line, hint) = crate::commands::tools::template(id, &picked).ok_or_else(|| AppError::refused(format!("no template for {id}")))?;
                self.command.text = line;
                self.command.hint = Some(hint);
                self.command.focus = true;
                self.developer.open = true;
                Ok(())
            }
            crate::commands::tools::Kind::App => self.app_tool(id),
        }
    }

    /// The tools the app handles itself: Preview Reference and the ECAD Dev tab.
    fn app_tool(&mut self, id: &str) -> Result<(), AppError> {
        match id {
            // The Renumber dialog (Renumber Wires opens it with Wires chosen).
            "ecad.renumber" => {
                self.open_renumber(false, false, None);
                Ok(())
            }
            "ecad.renumberwires" => {
                self.open_renumber(false, true, None);
                Ok(())
            }
            "ecad.finalise" => {
                self.open_renumber(true, false, None);
                Ok(())
            }
            "ecad.cablepreview" => self.preview_reference(),
            "ecad.dev.debugger" => {
                self.toggle_debugger();
                Ok(())
            }
            "ecad.dev.snapshot" => {
                let r = self.export_snapshot("manual");
                self.dialogs.notice = Some(match &r {
                    Ok(p) => tr!(
                        "commands.run.snapshot_written_to_p_note",
                        p = p.display().to_string(),
                        note = crate::text::label(SNAPSHOT_NOTE).to_string()
                    ),
                    Err(e) => format!("Snapshot not written: {e}"),
                });
                r.map(|_| ())
            }
            "ecad.dev.command" => {
                self.developer.open = true;
                self.command.focus = true;
                Ok(())
            }
            _ => Err(AppError::refused(format!("unknown ECAD tool {id}"))),
        }
    }

    /// The current selection and the ECAD objects it names (empty off an ECAD page).
    pub(crate) fn picked(&mut self) -> crate::commands::tools::Picked {
        let Ok(st) = self.cad.session.state() else { return crate::commands::tools::Picked::default() };
        let (uid, handles) = (st.uid, st.selection.clone());
        let Some(p) = self.project.as_ref() else { return crate::commands::tools::Picked { handles, ..Default::default() } };
        let fallback = crate::commands::tools::Picked { handles: handles.clone(), ..Default::default() };
        p.read(&mut self.cad.session, |p, _| crate::commands::tools::Picked::from_selection(p, uid, handles)).unwrap_or(fallback)
    }

    /// Start Place Symbol for a choice of the search window's second step: the symbol, and the
    /// device it joins (as `D` and its tag would), so the next click on the page places it.
    ///
    /// # Errors
    /// The command's refusal.
    pub fn start_choice(&mut self, choice: &crate::library::search::Choice) -> Result<(), AppError> {
        if let Some(device) = choice.next {
            return self.start_next(device, &choice.symbol.to_string(), Some(choice.symbol));
        }
        self.start_pick(crate::library::search::Pick::Symbol(choice.symbol))?;
        let r = match &choice.device {
            Some(tag) => self
                .cad
                .session
                .input(ecad_canvas::Input::Keyword(tr!("commands.actions.device").into()))
                .and_then(|()| self.cad.session.input(ecad_canvas::Input::Text(tag.clone())))
                .map_err(|e| e.to_string()),
            None => Ok(()),
        };
        if let Err(e) = &r {
            self.cad.session.echo(e.clone());
        }
        self.after_logic();
        r.map_err(AppError::refused)
    }

    /// Start Place Symbol for a search row: a symbol goes to the insertion point, a device asks
    /// which symbol to add to it. Refusals are echoed at the command line.
    ///
    /// # Errors
    /// The command's refusal.
    pub fn start_pick(&mut self, pick: crate::library::search::Pick) -> Result<(), AppError> {
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        // The picker's chip names the symbol being placed.
        self.shell.tools.placing.symbol = match &pick {
            crate::library::search::Pick::Symbol(k) => Some(*k),
            _ => None,
        };
        // A cable mark (a twist, a screen) is drawn on a cable's cores, never placed as a device: its tile starts
        // Cable mark with that mark chosen.
        if let crate::library::search::Pick::Symbol(
            k @ (ecad_electrical::symbols::StarterKey::Twist | ecad_electrical::symbols::StarterKey::Screen),
        ) = pick
        {
            let mut r = self.cad.session.start("cablemark");
            if r.is_ok() && k == ecad_electrical::symbols::StarterKey::Screen {
                r = self.cad.session.input(ecad_canvas::Input::Keyword(ecad_electrical::cables::cable_marks::SCREEN_KEYWORD.into()));
            }
            let r = r.map_err(|e| e.to_string());
            if let Err(e) = &r {
                self.cad.session.echo(e.clone());
            }
            self.command.focus_drawing = true;
            self.after_logic();
            return r.map_err(AppError::refused);
        }
        // A reference arrow needs its To or From and its link, which Add reference asks for.
        if let crate::library::search::Pick::Symbol(k) = &pick
            && k.is_continuation()
        {
            self.command.focus_drawing = true;
            return self.start_command("addreference");
        }
        let text = match pick {
            crate::library::search::Pick::Symbol(k) => k.to_string(),
            crate::library::search::Pick::Device(tag) => tag,
            crate::library::search::Pick::Project(k) => k,
            // Pages and actions are run by the shell, and a row of the Devices list by `place_device`.
            crate::library::search::Pick::Next(_) | crate::library::search::Pick::Page(_) | crate::library::search::Pick::Action(_) => return Ok(()),
        };
        let r = self.cad.session.start("place").and_then(|()| self.cad.session.input(ecad_canvas::Input::Text(text))).map_err(|e| e.to_string());
        if let Err(e) = &r {
            self.cad.session.echo(e.clone());
        }
        self.command.focus_drawing = true;
        self.after_logic();
        r.map_err(AppError::refused)
    }

    /// What the picker's search does when it finds nothing: Place Symbol asks for a symbol again and offers none, so the
    /// symbol placed before is not on the cursor as if it had been found.
    pub(crate) fn place_no_symbol(&mut self) {
        if let Err(e) = self.cad.session.input(ecad_canvas::Input::Keyword(ecad_engine::devices::NO_SYMBOL.into())) {
            self.cad.session.echo(e.to_string());
        }
        self.after_logic();
    }

    /// Show or hide the debugger, inline in the Project panel's Developer section (which unfolds).
    pub fn toggle_debugger(&mut self) {
        self.debugger.open = !self.debugger.open;
        if self.debugger.open {
            self.developer.open = true;
            self.developer.body = developer::Body::Debugger;
            self.refresh_debugger(false);
        } else if self.developer.body == developer::Body::Debugger {
            self.developer.body = developer::Body::None;
        }
    }

    /// **Inspect Project** in the Developer section: a readable summary of the project (pages,
    /// devices, cables, counts, file and transaction), shown there. Read only.
    pub fn inspect_project(&mut self) {
        self.developer.open = true;
        self.developer.body = developer::Body::Inspect;
        let Some(p) = self.project.clone() else {
            self.developer.inspect = Some(tr!("commands.run.no_ecad_project_is_open").into());
            return;
        };
        let file = self.status().map(|s| status_line(&s)).unwrap_or_default();
        let text = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let mut out = vec![
                file,
                tr!(
                    "commands.run.transaction_ledger_saved_through_ledger2",
                    ledger = p.ledger.head().to_string(),
                    ledger2 = p.ledger.persisted().to_string()
                ),
            ];
            out.push(String::new());
            out.push(tr!("commands.run.pages_count", count = (doc.page_order().len()).to_string()));
            for (i, page) in doc.page_order().iter().enumerate() {
                let title = doc.pages().get(page).map(|x| x.title.as_str()).unwrap_or_default();
                let items = doc.items().values().filter(|it| it.page == *page).count();
                out.push(tr!(
                    "commands.run.i_title_items_items_page",
                    i = format!("{:>3}", i + 1),
                    title = title.to_string(),
                    items = items.to_string(),
                    page = page.hex().to_string()
                ));
            }
            let devices = ecad_electrical::devices::json::devices(doc, None);
            out.push(String::new());
            out.push(tr!("commands.run.devices_count", count = devices.len().to_string()));
            for c in &devices {
                out.push(format!(
                    "  {:<8} {}  ({})  {}",
                    ecad_electrical::devices::tags::tag_words(doc, *c),
                    ecad_electrical::devices::tags::description(doc, *c),
                    ecad_electrical::devices::tags::pages_words(doc, *c),
                    c.hex()
                ));
            }
            out.push(String::new());
            out.push(tr!("commands.run.cables_count", count = (doc.cables().len()).to_string()));
            for (k, cable) in doc.cables() {
                out.push(tr!(
                    "commands.run.k_count_members_k2",
                    k = format!("{:<8}", ecad_electrical::cables::cable_title(doc, *k)),
                    count = cable.cores.len().to_string(),
                    k2 = k.hex().to_string()
                ));
            }
            out.push(String::new());
            out.push(tr!(
                "commands.run.counts_count_components_count2_connection",
                count = (doc.devices().len()).to_string(),
                count2 = (doc.connection_points().len()).to_string(),
                count3 = (doc.wires().len()).to_string(),
                count4 = (doc.items().len()).to_string(),
                count5 = (doc.representations().len()).to_string(),
                count6 = (doc.definitions().len()).to_string()
            ));
            out.join("\n")
        });
        self.developer.inspect = Some(text.unwrap_or_else(|e| tr!("commands.run.the_project_could_not_be_read", e = e.to_string())));
    }

    /// Act on what the Developer section asked for.
    pub(crate) fn developer_action(&mut self, a: developer::Action) {
        match a {
            developer::Action::Run(line) => {
                let n = self.cad.session.log.len();
                let failed = self.submit_command(&line);
                self.developer.reply = self.cad.session.log.iter().skip(n).filter(|l| !l.starts_with("Command: ")).take(40).cloned().collect();
                if failed.is_some() {
                    self.command.text = line; // kept for correction
                }
            }
            developer::Action::ToggleDebugger => self.toggle_debugger(),
            developer::Action::Inspect => self.inspect_project(),
            developer::Action::Snapshot => {
                let _ = self.app_tool("ecad.dev.snapshot");
            }
            developer::Action::Debugger(a) => {
                let close = a == crate::developer::debugger::Action::Close;
                self.debugger_action(a);
                if close {
                    self.developer.body = developer::Body::None;
                }
            }
        }
    }

    /// Bring the debugger's snapshot up to date (a new one only when something changed, or
    /// always with `force`). The project is locked only while it is copied.
    pub fn refresh_debugger(&mut self, force: bool) {
        if let Some(p) = &self.project {
            self.debugger.refresh(p, &mut self.cad.session, force);
        }
    }

    /// Apply a debugger action that needs the project (Refresh, a check).
    pub fn debugger_action(&mut self, a: crate::developer::debugger::Action) {
        if let Some(p) = &self.project {
            self.debugger.apply(a, p, &mut self.cad.session);
        }
    }

    /// Act on one thing the Project panel asked for. Writes go through the page commands' JSON
    /// forms on the command path, so each is exactly that command's transaction and one undo step.
    pub fn panel_action(&mut self, a: crate::pages::project_panel::Action) {
        use crate::pages::project_panel::Action as A;
        self.panel.note = None;
        match a {
            A::Open(page) => {
                // A plain page switch gets the page's stored view back.
                self.shell.restore_view = true;
                let _ = self.pick_page(page);
            }
            A::OpenSheet(page, sheet) => {
                self.show_a_page_tab();
                self.show_sheet(page, sheet);
            }
            A::New => self.open_new_page_box(),
            A::Rename(page, title) => match self.run_typed::<page_edits::Renamepage>(&page_edits::RenamepageParams { page, title: title.clone() }) {
                None => self.panel.rename = None,
                Some(e) => {
                    if let Some(r) = &mut self.panel.rename {
                        r.text = title;
                        r.error = Some(e);
                    }
                }
            },
            A::Move(page, index) => {
                let _ = self.run_typed::<page_edits::Movepage>(&page_edits::MovepageParams { page, index: Some(index), folder: None });
            }
            A::Preview(page) => self.preview_page(page),
            A::NewProject => self.close_then(AfterClose::New),
            A::OpenProject => self.open_project_dialog(),
            A::SaveAs => self.request_save_as(),
            A::UseSample => self.use_open_sample(),
            A::CloseProject => self.ask_to_close(),
            A::RenameInBox(page) => self.open_rename_box(Some(page)),
            A::GotoSymbols(reps) => {
                let _ = self.goto_symbols(&reps);
            }
            A::OpenSymbols(reps) => {
                if self.goto_symbols(&reps).is_ok() {
                    self.leave_list();
                }
            }
            // A drag has nowhere to go with no page shown.
            A::PlaceDevice { dragged: true, .. } if self.shell.page_rect.is_none() => {}
            A::PlaceDevice { device, dragged } => self.place_device(device, dragged),
            A::PlaceFootprint(device) => {
                // Place by tag…'s own answers, then the device.
                let by_tag = match crate::commands::actions::find("panel.place_tag").map(|a| a.params) {
                    Some(crate::commands::actions::Params::StartWith(a)) => a,
                    _ => &[],
                };
                let started = self.start_command("placefootprint").and_then(|()| {
                    by_tag
                        .iter()
                        .map(|x| x.to_string())
                        .chain(std::iter::once(device.hex()))
                        .try_for_each(|x| self.cad.session.cmdline(&x).map_err(|e| crate::AppError::refused(e.to_string())))
                });
                if let Err(e) = started {
                    self.cad.session.echo(e.to_string());
                }
            }
            A::GotoCheck(check) => {
                let _ = self.goto_check(&check);
            }
            A::OpenCheck(check) => {
                let _ = self.open_check(&check);
            }
            A::RenumberPage(page) => {
                if self.show_page(page).is_ok() {
                    self.panel.tab = crate::pages::project_panel::Tab::Pages;
                    self.panel.start_number_edit(page);
                }
            }
            A::MoveTable(check) => {
                if self.goto_check(&check).is_ok() {
                    if self.cad.session.running.is_some() {
                        self.cad.session.cancel();
                    }
                    if let Err(e) = self.cad.session.start("mirrormove") {
                        self.cad.session.echo(e.to_string());
                    }
                    self.after_logic();
                }
            }
            A::JoinWires(page, at) => {
                if self.show_page(page).is_ok() {
                    let _ = self.run_line(&format!("joinwires {}", json!({"at": [at.x, at.y]})));
                }
            }
            A::NumberThem => {
                let _ = self.run_line(&format!("renumberwires {}", json!({"scope": "unnumbered"})));
            }
            A::Finalise => self.open_renumber(true, false, None),
            A::Renumber => self.open_renumber(false, false, None),
            A::RenumberFolder(f) => self.open_renumber(false, false, Some(f)),
            A::UseContext(c, a) => {
                let tag = self.project.clone().and_then(|p| {
                    p.read(&mut self.cad.session, |p, _| ecad_electrical::locations::shared_context(p.ledger.document(), c, a)).ok().flatten()
                });
                if let Some(tag) = tag {
                    use ecad_electrical::locations::commands::locations::{Setlocation, SetlocationParams};
                    let p = SetlocationParams { device: Some(c.into()), devices: None, value: Some(Some(tag)), aspect: Some(a), r#type: None };
                    let _ = self.run_typed::<Setlocation>(&p);
                }
            }
            A::GoToDevice(c) => {
                let rep = self.project.clone().and_then(|p| {
                    p.read(&mut self.cad.session, |p, _| ecad_electrical::symbols::reps::goto(p.ledger.document(), c, None)).ok().flatten()
                });
                if let Some(rep) = rep {
                    let _ = self.goto_symbol(rep);
                    self.leave_list();
                }
            }
            A::ChoosePart(c) => {
                self.settings.inspector.folded.set_folded("parts", false, false);
                self.panel_action(A::GoToDevice(c));
            }
            A::ShowDesignations => self.open_settings(settings::Section::Project),
            A::UpdateStarters => {
                let _ = self.run_line("starterupdate {}");
            }
            A::ShowReports => {
                self.reports_view();
                if let Some(r) = &mut self.dialogs.reports {
                    r.tab = crate::reports::panel::Tab::Bom;
                    r.only_flagged = true;
                    r.invalidate();
                }
            }
            // The terminal strip Checks fixes.
            A::OfferDrawn(c) => {
                let value = self.project.clone().and_then(|p| {
                    p.read(&mut self.cad.session, |p, _| {
                        // Every type at least its drawn positions.
                        ecad_electrical::terminal_strips::offer_drawn_value(p.ledger.document(), c)
                    })
                    .ok()
                });
                if let Some(v) = value {
                    use ecad_electrical::terminal_strips::commands::strip::{Strip, StripParams};
                    let _ = self.run_typed::<Strip>(&StripParams { strip: Some(c), offer: Some(Some(v)), ..StripParams::default() });
                }
            }
            A::RenumberStrip(c) => {
                use ecad_electrical::numbering::commands::{RenumberKind, RenumberParams, ScopeParam};
                let _ = self.renumber_call(crate::devices::renumber_dialog::Ask::Renumber(RenumberParams {
                    kind: Some(ecad_electrical::commands::input::Said(RenumberKind::TerminalBlocks)),
                    scope: Some(ScopeParam::Word("selection".into())),
                    strips: Some(Some(vec![c.hex()])),
                    ..RenumberParams::default()
                }));
            }
            A::SetCores(k) => self.focus_cable_cores(k),
            A::NextFreeCore(w) => {
                let label = self.project.clone().and_then(|p| {
                    p.read(&mut self.cad.session, |p, _| {
                        let doc = p.ledger.document();
                        doc.cables_of(w).first().and_then(|k| ecad_electrical::cables::cores::next_free_label(doc, *k))
                    })
                    .ok()
                    .flatten()
                });
                if let Some(l) = label {
                    let _ = self.run_line(&format!("cablecore {}", json!({"wire": w.hex(), "core": l})));
                }
            }
            // The page row's wheel.
            A::PageWheel(page, at) => self.open_page_wheel(page, at),
            // The lone pins' mates, through Place ▸ Connector's prompts (connector,
            // halves, draw), as a person answers them.
            A::PlaceMates(c, side) => {
                let tag = self.project.clone().and_then(|p| {
                    p.read(&mut self.cad.session, |p, _| ecad_electrical::devices::tags::tag_of(p.ledger.document(), c).map(str::to_string))
                        .ok()
                        .flatten()
                });
                if let Some(tag) = tag {
                    let half = if side == ecad_electrical::symbols::Side::Socket { tr!("commands.run.socket") } else { tr!("commands.run.plug") };
                    for line in ["connector", tag.as_str(), half, tr!("commands.run.pins")] {
                        if self.run_line(line).is_some() {
                            break;
                        }
                    }
                }
            }
            A::AccessoryFix(fix, i) => {
                let cmd: Option<String> = self.project.clone().and_then(|p| {
                    p.configure(&mut self.cad.session, |p| {
                        let doc = p.ledger.document();
                        ecad_electrical::reports::accessory_fix_commands(doc, p.derived().plc(doc), fix)
                            .into_iter()
                            .nth(i)
                            .map(|(_, c, v)| format!("{c} {v}"))
                    })
                    .ok()
                    .flatten()
                });
                if let Some(line) = cmd {
                    let _ = self.run_line(&line);
                }
            }
            A::EditPlcVariable(slot, channel) => {
                self.open_reports();
                self.show_list(crate::shell::ListsView::Plc);
                if let Some(r) = &mut self.dialogs.reports {
                    r.io.edit_variable(slot, channel);
                    r.invalidate();
                }
            }
            A::OpenStandards(word) => self.open_standards_at(word),
            A::RatingFix(f) => self.rating_fix(f),
            A::CoreFix(f, k) => self.core_fix(f, k),
            A::CableFix(f, k) => self.cable_fix(f, k),
            A::EditTitleBlock(page, item) => self.open_title_blocks(Some((page, item))),
            A::ClearPageSheet(page) => {
                let _ = self.run_typed::<props::Pageprops>(&props::PagepropsParams { page: Some(page), sheet: Some(None), ..Default::default() });
            }
            A::ShowCables => {
                // Wiring ▸ Cables, where each cable's checks are a column.
                self.open_reports();
                self.show_list(crate::shell::ListsView::Cables);
            }
            A::Reports => self.reports_view(),
            A::OpenPowerSettings => self.open_settings(crate::settings::Section::Panel),
            A::ShowPower(c) => self.show_power(Some(c), None),
            A::ShowHeat(e) => self.show_power(None, Some(e)),
            A::UpdateFrom3d(e) => {
                let tag = self.enclosure_code(e);
                self.update_from_3d(e, &tag);
            }
            A::LinkTo3d(e, link) => {
                let tag = self.enclosure_code(e);
                self.link_to_3d(e, &tag, link);
            }
            A::OpenPotentials => self.open_potentials(),
            A::HelpOn(kind) => self.open_help_on(kind),
            A::ProjectDevices => self.show_list(shell::ListsView::Devices),
            A::PrintBook(folder) => {
                self.open_print_book(folder);
                self.release_view(shell::ReleaseTab::Publish);
            }
            A::Release => {
                self.open_release(None);
                self.release_view(shell::ReleaseTab::Revisions);
            }
            A::NewGenerated(kind) => {
                let folder = self.panel.target_folder();
                let _ = self.run_typed::<Newpage>(&NewpageParams { generated: Some(kind), folder, ..Default::default() });
            }
            // New page ▸ Panel layout…: the picker on its locations.
            A::NewPanelLayout => self.open_panel_layout_picker(),
            // New page ▸ Terminal strips.
            A::NewStripPage => {
                let p = NewpageParams {
                    generated: Some(ecad_model::GenKind::TerminalBlocks),
                    style: Some(ecad_electrical::defaults::strip_pages::StripPageForm::Graphic),
                    folder: self.panel.target_folder(),
                    ..Default::default()
                };
                let _ = self.run_typed::<Newpage>(&p);
            }
            A::MoveInto { page, folder, index } => {
                let _ = self.run_typed::<page_edits::Movepage>(&page_edits::MovepageParams { page, index, folder: Some(folder) });
            }
            A::MoveFolder { folder, parent } => {
                if let Some(e) = self.run_typed::<folders::Movefolder>(&folders::MovefolderParams { folder, parent: Some(parent), index: None }) {
                    self.panel.note = Some(e);
                }
            }
            A::NewFolder(parent) => {
                match self.call::<folders::Newfolder>(folders::NewfolderParams { name: tr!("commands.actions.new_folder").into(), parent }) {
                    Ok(made) => {
                        self.refresh_panel();
                        self.panel.folded.remove(&made.folder);
                        self.panel.start_folder_rename(made.folder);
                    }
                    Err(e) => self.panel.note = Some(e.to_string()),
                }
            }
            A::RenameFolder(folder, name) => {
                match self.run_typed::<folders::Renamefolder>(&folders::RenamefolderParams { folder, name: name.clone() }) {
                    None => self.panel.folder_rename = None,
                    Some(e) => {
                        if let Some(r) = &mut self.panel.folder_rename {
                            r.text = name;
                            r.error = Some(e);
                        }
                    }
                }
            }
            A::DeleteFolder(folder) => {
                let _ = self.run_typed::<folders::Deletefolder>(&folders::DeletefolderParams { folder });
            }
            // A group row's + opens the + Page picker, adding last in
            // that group.
            A::NewPageIn(Some(f)) => {
                let (at, above) = self.picker_anchor();
                self.open_new_page_picker(at, above, None, Some(f));
            }
            A::NewPageIn(None) => {
                self.open_new_page_box();
                self.dialogs.new_page_folder = None;
            }
            A::SetFolderStart(folder, start) => {
                match self.run_typed::<page_types::Folderprops>(&page_types::FolderpropsParams { folder, start: Some(start) }) {
                    None => self.panel.start_edit = None,
                    Some(e) => {
                        if let Some(r) = &mut self.panel.start_edit {
                            r.error = Some(e);
                        }
                    }
                }
            }
            A::RenumberPages(folder) => {
                if let Some(e) = self.run_typed::<page_types::Renumberpages>(&page_types::RenumberpagesParams { folder }) {
                    self.panel.note = Some(e);
                }
            }
            A::RunLine(line) => {
                if let Some(e) = self.run_line(&line) {
                    self.panel.note = Some(e);
                }
            }
            A::DuplicatePage(page) => {
                if let Some(e) = self.run_typed::<Duplicatepage>(&DuplicatepageParams { page: Some(page) }) {
                    self.panel.note = Some(e);
                }
            }
            A::DeletePages(pages) if self.panel.layout_of(&pages).is_some() => {
                if let Some(e) = self.panel.layout_of(&pages) {
                    self.ask_delete_enclosure(e);
                }
            }
            A::AskDeleteEnclosure(e) => self.ask_delete_enclosure(e),
            A::DeletePages(pages) => {
                if let Some(e) =
                    self.run_typed::<Deletepage>(&DeletepageParams { page: None, pages: Some(ecad_electrical::commands::input::Bounded(pages)) })
                {
                    self.panel.note = Some(e);
                }
            }
            A::SetNumber(page, number) => {
                match self.run_typed::<props::Pageprops>(&props::PagepropsParams {
                    page: Some(page),
                    number: Some(Some(number.clone())),
                    ..Default::default()
                }) {
                    None => self.panel.number_edit = None,
                    Some(e) => {
                        if let Some(r) = &mut self.panel.number_edit {
                            r.text = number;
                            r.error = Some(e);
                        }
                    }
                }
            }
            A::BackToCurrent => {
                let _ = self.run_line("closerevision {}");
                self.dialogs.preview = None;
            }
            A::RevisionPage(page) => self.preview_revision_page(page),
            A::History(d) => self.history_action(d),
            A::SetDeviceProperty { component, key, value, conflict } => {
                use ecad_electrical::commands::input::{Said, Words};
                let conflict = conflict.and_then(ecad_electrical::properties::commands::Conflict::read).map(Said);
                let p = ecad_electrical::properties::commands::SetpropParams {
                    conflict,
                    ..ecad_electrical::properties::commands::SetpropParams::device(component, key, Some(value.clone()))
                };
                if let Some(e) = self.run_typed_refusal::<ecad_electrical::properties::commands::Setprop>(&p) {
                    self.panel.devices.refused(component, key, &value, e);
                } else {
                    self.panel.devices.error = None;
                }
            }
        }
        self.refresh_panel();
    }

    /// Show branch `branch` (its ID or name); a refusal shows in the History card.
    pub fn switch_branch(&mut self, branch: &str) {
        self.history_action(crate::history::panel::Do::Run(crate::history::panel::Write::switch(branch.to_string())));
        if self.panel.history.note.is_some() {
            self.open_card(crate::shell::cards::Card::History);
        }
    }

    /// Act on what the History tab asked for: each write runs its history command.
    pub fn history_action(&mut self, d: crate::history::panel::Do) {
        use crate::history::panel::{Do, Write};
        use ecad_engine::history::{branches, checkpoints, points};
        match d {
            Do::Run(w) => {
                let r = match &w {
                    Write::Switch(p) => self.click::<branches::Switchbranch>(p).map(drop),
                    Write::Reopen(p) => self.click::<branches::Reopenbranch>(p).map(drop),
                    Write::Checkpoint(p) => self.click::<checkpoints::Checkpoint>(p).map(drop),
                    Write::Branch(p) => self.click::<branches::Branch>(p).map(drop),
                    Write::Rename(p) => self.click::<branches::Renamebranch>(p).map(drop),
                    Write::Archive(p) => self.click::<branches::Archivebranch>(p).map(drop),
                    Write::Restore(p) => self.click::<points::Restore>(p).map(drop),
                };
                match r {
                    Ok(()) => {
                        self.panel.history.done();
                        // The same refresh as for a typed command.
                        self.sync_branch();
                    }
                    Err(e) => self.panel.history.refused(e.to_string()),
                }
            }
            Do::AskRestore(params) => match self.click::<points::Restore>(&points::RestoreParams::of(params.clone(), true)) {
                Ok(ecad_engine::history::replies::RestoreReply::Preview { question, .. }) => {
                    self.panel.history.dialog = Some(crate::history::panel::Dialog::Restore { params, question });
                }
                Ok(ecad_engine::history::replies::RestoreReply::Restored { .. }) => {
                    self.panel.history.refused(tr!("commands.run.the_restore_was_made_instead_of").to_string());
                }
                Err(e) => self.panel.history.refused(e.to_string()),
            },
            Do::SaveAs => self.request_save_as(),
            Do::Compare(rev) => self.compare(Some(rev), None),
            Do::ShowPoint(params) => match self.click::<points::Showpoint>(&params) {
                Ok(_) => self.dialogs.preview = None,
                Err(e) => self.panel.history.refused(e.to_string()),
            },
            Do::AskMerge(target) => self.ask_merge(target),
        }
    }

    /// Open the merge dialog for `target` with its preview:
    /// nothing is written until Merge; a merge into another branch than the one shown says it
    /// switches there first.
    pub fn ask_merge(&mut self, target: crate::history::merge_dialog::MergeTarget) {
        use ecad_engine::history::{merging, replies::MergeReply};
        let ask = merging::MergeParams { preview: Some(true), ..target.params() };
        match self.click::<merging::Merge>(&ask) {
            Ok(MergeReply::Preview(v)) => {
                let shown = self.branch_info().map(|b| b.name).unwrap_or_else(|| "main".into());
                let note = (!v.update && v.into != shown)
                    .then(|| tr!("commands.run.this_switches_to_into_saving_shown", into = v.into.to_string(), shown = shown.to_string()));
                self.dialogs.merge = Some(crate::history::merge_dialog::MergeDialog::new(target, *v, note));
            }
            Ok(_) => self.panel.history.refused(tr!("commands.run.the_merge_did_not_answer_with").to_string()),
            Err(e) => self.panel.history.refused(e.to_string()),
        }
    }

    /// Open the Renumber dialog, or Finalise numbering (`finalise`), with
    /// Wires chosen (`wires`) or a folder preset; its preview is computed now (reads only).
    pub fn open_renumber(&mut self, finalise: bool, wires: bool, folder: Option<ecad_model::FolderId>) {
        self.open_renumber_on(finalise, wires, folder, None);
    }

    /// Open the Renumber dialog from the Wires table: on `picked`, or on every wire when none is picked.
    pub fn open_renumber_wires(&mut self, picked: &[ecad_model::WireId]) {
        self.open_renumber_on(false, true, None, Some(picked));
    }

    /// The dialog; `picked` are a table's wires, taken in place of what is selected on the page.
    fn open_renumber_on(&mut self, finalise: bool, wires: bool, folder: Option<ecad_model::FolderId>, picked: Option<&[ecad_model::WireId]>) {
        let Some(p) = self.project.clone() else { return };
        let read_only = self.header().read_only;
        let (uid, handles) = match self.cad.session.state() {
            Ok(st) => (Some(st.uid), st.selection.clone()),
            Err(_) => (None, Vec::new()),
        };
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let objects = match picked {
                Some(wires) => wires.iter().map(|w| w.hex()).collect(),
                None => {
                    uid.and_then(|u| p.page_of(u)).map(|pg| ecad_engine::properties::props::selected_objects(p, pg, &handles)).unwrap_or_default()
                }
            };
            (
                ecad_electrical::numbering::commands::choices(doc),
                objects,
                ecad_electrical::devices::padding(doc),
                u8::try_from(doc.settings().wiring.digits()).unwrap_or(ecad_model::connectivity::wiring::MAX_DIGITS),
            )
        });
        let Ok((choices, objects, digits, wire_digits)) = read else { return };
        let mut d = crate::devices::renumber_dialog::RenumberDialog::new(&choices, objects, digits, read_only, finalise);
        if wires {
            d = d.for_wires(wire_digits);
        }
        if let Some(f) = folder {
            d = d.for_folder(f);
        }
        if picked.is_some() {
            d = d.for_selection();
        }
        self.show_renumber(d);
    }

    /// Open the Renumber dialog on strip `strip`'s terminals.
    pub(crate) fn open_renumber_strip(&mut self, strip: ecad_model::DeviceId) {
        self.open_renumber(false, false, None);
        if let Some(d) = self.dialogs.renumber.take() {
            self.show_renumber(d.for_strip(strip));
        }
    }

    /// Show the Renumber dialog `d`, its preview computed now (reads only).
    fn show_renumber(&mut self, mut d: crate::devices::renumber_dialog::RenumberDialog) {
        if let Ok(a) = d.params(true) {
            match self.renumber_call(a) {
                Ok(r) => d.preview = r.preview().unwrap_or_default(),
                Err(e) => d.error = Some(e.to_string()),
            }
        }
        self.dialogs.renumber = Some(d);
    }

    /// Run what the Renumber dialog asks (`renumber` or `finalise`); a refusal is echoed too.
    ///
    /// # Errors
    /// The command's refusal, in words.
    pub fn renumber_call(
        &mut self, ask: crate::devices::renumber_dialog::Ask,
    ) -> Result<ecad_electrical::numbering::commands::RenumberReply, AppError> {
        use crate::devices::renumber_dialog::Ask;
        use ecad_electrical::numbering::commands::{Finalise, Renumber};
        let r = match ask {
            Ask::Renumber(p) => self.call::<Renumber>(p),
            Ask::Finalise(p) => self.call::<Finalise>(p),
        };
        (r.map_err(|e| {
            let e = e.to_string();
            self.cad.session.echo(e.clone());
            e
        }))
        .map_err(AppError::refused)
    }

    /// The provisional question before an issue, for the refused `line`.
    pub(crate) fn ask_issue_provisional(&mut self, line: String) {
        let Some(p) = self.project.clone() else { return };
        let items = p.read(&mut self.cad.session, |p, _| ecad_electrical::numbering::commands::provisional_items(p.ledger.document()));
        if let Ok(items) = items {
            self.dialogs.issue_prompt = Some((line, format!("{}:\n{}", items.words(), items.list_line())));
        }
    }

    /// Go to `page`, for a button that leads there: it is made the active page ([`App::open_page_here`]), in the workspace
    /// that shows its kind.
    ///
    /// # Errors
    /// No project, or the page cannot be shown (echoed at the command line).
    pub fn show_page(&mut self, page: PageId) -> Result<(), AppError> {
        self.open_page_here(page)?;
        self.follow_page();
        Ok(())
    }

    /// Make `page` the active page: a command waiting at a prompt is cancelled first (nothing written), then the page is
    /// shown in the one page window. A preview of that page closes. The workspace stays.
    ///
    /// # Errors
    /// No project, or the page cannot be shown (echoed at the command line).
    pub(crate) fn open_page_here(&mut self, page: PageId) -> Result<(), AppError> {
        let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        let r = p.open_page(&mut self.cad.session, page).map(|_| ());
        if let Err(e) = &r {
            self.cad.session.echo(e.clone().to_string());
        }
        self.panel.reveal(page);
        self.after_logic();
        if r.is_ok() {
            self.page_opened_here(page);
        }
        r.map_err(AppError::from)
    }

    /// Show sheet `sheet` (0-based) of `page`, as a click on its row under the page does (a command waiting at a prompt
    /// is cancelled first; the workspace stays): its rows as last worked out, followed from there ([`App::follow_lists`]). Returns whether it is
    /// shown; a refusal is echoed.
    pub fn show_sheet(&mut self, page: PageId, sheet: usize) -> bool {
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        let Some(p) = self.project.clone() else { return false };
        let r = p.open_sheet(&mut self.cad.session, page, sheet);
        if let Err(e) = &r {
            self.cad.session.echo(e.to_string());
        }
        self.panel.reveal(page);
        self.after_logic();
        if r.is_ok() {
            self.page_opened_here(page);
        }
        r.is_ok()
    }

    /// Show `page` at `at` as a go-to does: on a report page of several sheets, the sheet `at`
    /// lies on ([`ecad_engine::Project::sheet_at`]). The workspace stays. Returns the point on the shown sheet, `None`
    /// when the page cannot be shown (echoed).
    fn show_page_at(&mut self, page: PageId, at: ecad_model::Pt) -> Option<ecad_model::Pt> {
        let p = self.project.clone()?;
        let (sheet, local) = p.read(&mut self.cad.session, |p, _| p.sheet_at(page, at)).ok()?;
        self.show_sheet(page, sheet).then_some(local)
    }

    /// The Devices tab's go to: `symbol`'s page becomes the active page (the path of `openpage` and
    /// Go to Reference), the view is centred on it at the current zoom and it is selected.
    ///
    /// # Errors
    /// No project, an unknown symbol, or a page that cannot be shown (echoed).
    pub fn goto_symbol(&mut self, symbol: ecad_model::RepresentationId) -> Result<(), AppError> {
        self.goto_symbols(&[symbol])
    }

    /// The Devices tab's go to for a device: the first of `symbols` is gone to as
    /// [`App::goto_symbol`] does, and every one of `symbols` on its page is selected (a device's
    /// symbols on other pages are not). A selection change only: nothing is recorded.
    ///
    /// # Errors
    /// No symbols, no project, an unknown first symbol, or a page that cannot be shown (echoed).
    pub fn goto_symbols(&mut self, symbols: &[ecad_model::RepresentationId]) -> Result<(), AppError> {
        let symbol = *symbols.first().ok_or(AppError::refused("that device has no symbols"))?;
        let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
        let page = p
            .read(&mut self.cad.session, |p, _| ecad_engine::reports::device_list::symbol_target(p, symbol).map(|t| t.0))?
            .ok_or(AppError::refused("that symbol no longer exists"))?;
        self.show_page(page)?;
        let (_, at, handles) = p
            .read(&mut self.cad.session, |p, _| {
                let (pg, at, mut handles) = ecad_engine::reports::device_list::symbol_target(p, symbol)?;
                for rep in symbols.iter().skip(1) {
                    if let Some((other, _, more)) = ecad_engine::reports::device_list::symbol_target(p, *rep)
                        && other == pg
                    {
                        handles.extend(more);
                    }
                }
                Some((pg, at, handles))
            })?
            .ok_or(AppError::refused("that symbol no longer exists"))?;
        if let (Some(at), Ok(st)) = (at, self.cad.session.state_mut()) {
            // The current zoom, as Go to Reference keeps it, within a readable range (a page shown
            // only while empty may have a tiny or a huge view).
            let height = st.view().height.clamp(GOTO_MIN_HEIGHT, GOTO_MAX_HEIGHT);
            let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(at.x, at.y), height });
        }
        self.cad.session.set_selection(handles);
        Ok(())
    }

    /// A check's go to: the row's page becomes the active page, the view is
    /// centred on its point at the current zoom (kept between 60 and 600 mm high), its object is
    /// selected, and a ring in the row's severity colour marks the point until the next change, Esc
    /// or a click on empty space. Nothing is recorded.
    ///
    /// # Errors
    /// No project, a row with no page, or a page that cannot be shown (echoed).
    pub fn goto_check(&mut self, check: &ecad_electrical::checks::Check) -> Result<(), AppError> {
        self.show_check_here(check)?;
        self.follow_page();
        Ok(())
    }

    /// [`App::goto_check`] in the workspace the person is in.
    fn show_check_here(&mut self, check: &ecad_electrical::checks::Check) -> Result<(), AppError> {
        let p = self.project.clone().ok_or(AppError::refused("no ECAD project is open"))?;
        let page = check.page.ok_or(AppError::refused("that row is not on a page"))?;
        let at = match check.at {
            Some(at) => Some(self.show_page_at(page, at).ok_or(AppError::refused("that page cannot be shown"))?),
            None => {
                self.open_page_here(page)?;
                None
            }
        };
        let handles = p.configure(&mut self.cad.session, |p| {
            p.display.goto_ring = at.map(|at| (page, at, check.severity()));
            ecad_engine::checks::handles_of(p, page, check.object)
        })?;
        if let (Some(at), Ok(st)) = (at, self.cad.session.state_mut()) {
            let height = st.view().height.clamp(GOTO_MIN_HEIGHT, GOTO_MAX_HEIGHT);
            let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(at.x, at.y), height });
        }
        self.cad.session.set_selection(handles);
        Ok(())
    }

    /// [`App::goto_check`] for who asks to be taken there: where no page is shown (the Checks screen, Release), the workspace
    /// changes to Draw, or to Panels for a panel's page.
    ///
    /// # Errors
    /// As [`App::goto_check`]; the workspace then stays.
    pub fn open_check(&mut self, check: &ecad_electrical::checks::Check) -> Result<(), AppError> {
        self.goto_check(check)?;
        self.leave_list();
        Ok(())
    }

    /// Where no page is shown, change to Draw, which gives way to Panels for a panel's page. Who follows a link sees where it goes.
    fn leave_list(&mut self) {
        if self.shell.page_rect.is_none() {
            self.set_workspace(crate::shell::Workspace::Draw);
        }
    }

    /// Go to the next check of the Checks list as it is sorted and filtered (`forward`), or to the one before, and say which
    /// it is, in the workspace the person is in. The list has its row picked.
    pub(crate) fn step_check(&mut self, forward: bool) {
        let Some(s) = self.panel.checks.step(forward) else { return };
        if self.show_check_here(&s.check).is_ok() {
            self.cad.session.echo(tr!("checks.panel.step", n = s.n, count = s.count, row = s.words));
        }
    }

    /// The go-to ring clears on Esc and on a click on empty space, i.e. a click on the drawing
    /// area with no object under the pointer; the next change or go-to clears
    /// it too. The project is touched only on such a frame.
    pub(crate) fn clear_goto_ring(&mut self, (esc, click): (bool, bool)) {
        if !(esc || click) {
            return;
        }
        if let Some(p) = self.project.clone()
            && p.is_attached(&self.cad.session)
        {
            let _ = p.configure(&mut self.cad.session, |p| p.display.goto_ring = None);
        }
    }

    /// Open the page name box for a new page, prefilled with its number (the panel's **+** and
    /// the New Page tool).
    /// Where the + Page picker opens when a panel + asked for it: at the pointer, worked out when
    /// it is first drawn.
    fn picker_anchor(&self) -> (Option<egui::Pos2>, bool) {
        (None, false)
    }

    /// Run a command's JSON form as the command path does, returning its result.
    /// A History or merge click's command: the command echoes its own
    /// line, so only a refusal is echoed here (`CadApp::run` would echo the reply's `message` a
    /// second time).
    pub(crate) fn run_click(&mut self, cmd: &str, params: serde_json::Value) -> Result<serde_json::Value, AppError> {
        let r = self.cad.session.execute(cmd, &params).map_err(|e| e.to_string());
        if let Err(e) = &r {
            self.note_error(Some(cmd), e);
            self.cad.session.echo(e.clone());
        }
        self.after_logic();
        r.map_err(AppError::refused)
    }

    /// Run command `C` with `params` as a History or merge click, as [`App::run_click`] does, and
    /// read its reply as its type.
    ///
    /// # Errors
    /// The command's refusal (echoed), or a reply that does not read as `C::Reply`, in words.
    pub(crate) fn click<C: ecad_electrical::commands::request::Request>(&mut self, params: &C::Params) -> Result<C::Reply, AppError> {
        let params = ecad_engine::commands::params_json::<C>(params).map_err(AppError::from)?;
        let r = self.run_click(C::ID, params)?;
        ecad_engine::commands::reply_of::<C>(r).map_err(AppError::from)
    }

    /// Run command `C` with `params` through the command path, as [`App::run_value`] does (its
    /// message echoed, the app refreshed after), and read its reply as its type.
    ///
    /// # Errors
    /// The command's refusal, in the session's words, or a reply that does not read as `C::Reply`.
    pub(crate) fn call<C: ecad_electrical::commands::request::Request>(&mut self, params: C::Params) -> Result<C::Reply, ecad_electrical::CmdError> {
        let params = ecad_engine::commands::params_json::<C>(&params)?;
        let _ = ecad_engine::commands::take_refusal(&mut self.cad.session);
        let r = self.cad.run(C::ID, params).map_err(|e| {
            ecad_engine::commands::take_refusal(&mut self.cad.session).unwrap_or_else(|| ecad_electrical::CmdError::refused(e.to_string()))
        });
        self.after_logic();
        ecad_engine::commands::reply_of::<C>(r?)
    }

    pub(crate) fn run_value(&mut self, cmd: &str, params: serde_json::Value) -> Result<serde_json::Value, AppError> {
        let r = self.cad.run(cmd, params).map_err(|e| e.to_string());
        self.after_logic();
        r.map_err(AppError::refused)
    }

    /// Checks' **Set cores…**: the cable's slash is shown and selected, so Properties
    /// shows its Cores field.
    pub fn focus_cable_cores(&mut self, cable: ecad_model::CableId) {
        let Some(p) = self.project.clone() else { return };
        let found = p
            .read(&mut self.cad.session, |p, _| {
                let doc = p.ledger.document();
                let (_, r) = doc.representations_of(ecad_model::Subject::Cable(cable)).find(|(_, r)| r.role == ecad_model::Role::Slash)?;
                let at = r.items.first().and_then(|i| doc.items().get(i)).and_then(|i| match &i.kind {
                    ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a, b }) => {
                        Some(ecad_model::Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0))
                    }
                    _ => None,
                });
                Some((r.page, r.items.clone(), at))
            })
            .ok()
            .flatten();
        let Some((page, items, at)) = found else {
            self.dialogs.notice = Some(tr!("commands.run.that_cable_has_no_slash_drawn").into());
            return;
        };
        if self.show_page(page).is_err() {
            return;
        }
        let handles = p
            .read(&mut self.cad.session, |p, _| {
                p.pages.get(&page).map(|v| items.iter().filter_map(|i| v.map.item(*i)).collect::<Vec<_>>()).unwrap_or_default()
            })
            .unwrap_or_default();
        if let (Some(at), Ok(st)) = (at, self.cad.session.state_mut()) {
            let height = st.view().height.clamp(GOTO_MIN_HEIGHT, GOTO_MAX_HEIGHT);
            let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(at.x, at.y), height });
        }
        self.cad.session.set_selection(handles);
    }

    /// Follow a link to `at` on `page`: the page is shown, centred there at the current zoom (kept readable), and a list with no page
    /// beside it gives way to it.
    pub fn goto_place(&mut self, page: PageId, at: ecad_model::Pt) {
        let Some(at) = self.show_page_at(page, at) else { return };
        self.follow_page();
        if let Ok(st) = self.cad.session.state_mut() {
            let height = st.view().height.clamp(GOTO_MIN_HEIGHT, GOTO_MAX_HEIGHT);
            let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(at.x, at.y), height });
        }
        self.leave_list();
    }
}

/// `line` (`name {json}`) with `key` set to `value` in its JSON (the issue's answer).
pub(crate) fn with_param(line: &str, key: &str, value: serde_json::Value) -> String {
    let (name, rest) = line.split_once(' ').unwrap_or((line, "{}"));
    let mut v: serde_json::Value = serde_json::from_str(rest).unwrap_or_else(|_| json!({}));
    if let Some(o) = v.as_object_mut() {
        o.insert(key.to_string(), value);
    }
    format!("{name} {v}")
}
