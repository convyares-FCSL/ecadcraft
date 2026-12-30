//! Panels ▸ 3D: an enclosure's way to its 3D design and back. **Export for 3D** writes it for the 3D program, and **Update from 3D**
//! lays it out on its layout page as it is there ([`super::update_from_3d`]). The layout page stays in view, and the card over its corner says
//! the state of the link; behind its **i** are the steps and the exchange folder they go through
//! ([`ecad_engine::underlay::exchange_folder`]).
//!
//! # Semantics
//! - The enclosure meant is the one of the layout page shown; with another page, the one picked in Panels ▸ Manage, else the first.
//! - Panels ▸ 3D shows its card whatever page is open; choosing 2D Layout or 3D opens the enclosure's layout page.
//! - Nobody names a file: the export goes to the project's subfolder of the exchange folder, and the drawing is taken from
//!   there.
//! - The exchange folder is made when the card comes into view and on export. The program says where it is
//!   ([`crate::shell::app::Files::exchange`]); without one, the card and the two buttons say so.

use ecad_engine::underlay::exchange_folder::Folder;
use ecad_model::objects::panel::in_3d::{LeftOut, LinkTo3d};
use ecad_model::{EnclosureId, PageId, ProjectId};
use ecad_text_macros::tr;
use ecad_widgets::Icon;
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect};
use serde_json::{Value, json};

use super::questions_from_3d::left_out_words;
use super::update_from_3d::State;
use crate::commands::ribbon::PanelsRun;
use crate::error::AppError;
use crate::shell::app::App;
use crate::shell::layout::Slots;
use crate::shell::ribbon::Greyed;
use crate::shell::tool_card::{self, Spot};
use crate::shell::{Tab, Workspace};
use crate::workspace::detail::Said;

/// The stable id (author id) of the exchange folder's path.
pub const FOLDER_PATH: &str = "ecad.panels.3d.folder";
/// The stable ids of the state of the link, and of the card's two buttons.
pub const STATE: &str = "ecad.panels.3d.state";
pub const UPDATE: &str = "ecad.panels.3d.update";
pub const FOLLOW: &str = "ecad.panels.3d.follow";
/// The most names of what was left out that the card and the form list; the rest are counted.
const LEFT_OUT_NAMED: usize = 5;
const CARD: &str = "ecad.panels.3d.card";
/// The card's button that shows and hides what it says about the link.
pub const ABOUT: &str = "ecad.panels.3d.about";
const CARD_W: f32 = 400.0;
/// The card's height until it was drawn once.
const CARD_H: f32 = 120.0;
/// The room the Copy button takes beside the folder's path.
const COPY_W: f32 = 90.0;

/// The enclosure Panels ▸ 3D is about now.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Current {
    pub(crate) enclosure: Option<EnclosureId>,
    pub(crate) code: String,
    pub(crate) layout: Option<PageId>,
    /// Whether the page shown is its layout page.
    on_layout: bool,
    /// Whether it follows 3D; `None` when it never took an update.
    pub(crate) link: Option<LinkTo3d>,
    /// What its last update left out, and why.
    pub(crate) left_out: Vec<LeftOut>,
}

/// The link to 3D as the enclosure's form in Properties says it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OnForm {
    state: State,
    link: Option<LinkTo3d>,
    left_out: Vec<String>,
    said: Option<Said>,
}

impl OnForm {
    pub(crate) fn section(&self, e: EnclosureId) -> crate::workspace::detail::Section {
        use crate::pages::project_panel::Action;
        let update = (tr!("cmd.panelfrom3d"), Action::UpdateFrom3d(e));
        let asks = match self.link {
            None => vec![update],
            Some(LinkTo3d::Follows) => vec![update, (tr!("cmd.paneldetach"), Action::LinkTo3d(e, LinkTo3d::Detached))],
            Some(LinkTo3d::Detached) => vec![(tr!("panels.update_3d.follow"), Action::LinkTo3d(e, LinkTo3d::Follows))],
        };
        let mut texts = vec![self.state.words().1];
        if let State::Unusable { why } = &self.state {
            texts.push(why.clone());
        }
        if !self.left_out.is_empty() {
            texts.push(tr!("panels.update_3d.left_out_last").to_string());
            texts.extend(self.left_out.iter().cloned());
        }
        crate::workspace::detail::Section { title: tr!("panels.update_3d.section"), texts, asks, said: self.said.clone(), ..Default::default() }
    }
}

/// What was left out, in words: the first [`LEFT_OUT_NAMED`] of them, then how many more.
fn left_out_named(of: &[LeftOut]) -> Vec<String> {
    let mut names: Vec<String> = of.iter().take(LEFT_OUT_NAMED).map(left_out_words).collect();
    let more = of.len().saturating_sub(LEFT_OUT_NAMED);
    if more > 0 {
        names.push(tr!("panels.update_3d.n_more", n = more as u64));
    }
    names
}

/// What the last step of the link to 3D did, or why it could not.
#[derive(Debug, Default)]
pub struct LinkSaid {
    pub error: Option<String>,
    /// What was done, and the page it shows on.
    pub result: Option<(PageId, String)>,
}

/// Panels ▸ 3D's state.
#[derive(Debug, Default)]
pub(crate) struct ThreeD {
    /// Whether the card says what the link is, its steps and its folder.
    pub(crate) about: bool,
    /// The card's height when it was last drawn.
    height: Option<f32>,
    /// The link as the enclosure's form shows it, on its layout page.
    pub(crate) on_form: Option<OnForm>,
    seen: Option<(u64, Option<PageId>, Option<EnclosureId>)>,
    pub(crate) current: Current,
    /// Whether its card was in view when the last frame was drawn.
    card: bool,
}

impl App {
    /// Read what the page shown is to Panels and which enclosure is meant.
    fn three_d_read(&mut self) {
        let Some(p) = self.project.clone() else {
            self.shell.panels.three_d.current = Current::default();
            return;
        };
        let Ok(at) = p.read(&mut self.cad.session, |p, _| p.change_count()) else { return };
        let active = self.panel.active;
        let picked = self.panels_picked().map(|(e, _)| e);
        let key = (at, active, picked);
        if self.shell.panels.three_d.seen == Some(key) {
            return;
        }
        let current = p
            .read(&mut self.cad.session, |p, _| {
                use ecad_electrical::panel;
                let doc = p.ledger.document();
                let of_page = active.and_then(|pg| match doc.pages().get(&pg).map(|x| &x.kind) {
                    Some(ecad_model::PageKind::PanelLayout { enclosure, .. }) => Some(*enclosure),
                    _ => None,
                });
                let enclosure = of_page.or(picked).or_else(|| panel::enclosures(doc).next().map(|(e, _)| e));
                let enc = enclosure.and_then(|e| doc.enclosures().get(&e).map(|x| (e, x)));
                Current {
                    enclosure,
                    code: enc.map(|(_, x)| panel::checks::code(doc, x)).unwrap_or_default(),
                    layout: enclosure.and_then(|e| panel::page_of(doc, e)),
                    link: enc.and_then(|(_, x)| x.in_3d.as_ref()).map(|s| s.link),
                    left_out: enc.and_then(|(_, x)| x.in_3d.as_ref()).map(|s| s.left_out.clone()).unwrap_or_default(),
                    on_layout: of_page.is_some(),
                }
            })
            .unwrap_or_default();
        let s = &mut self.shell.panels.three_d;
        if s.current.enclosure != current.enclosure && s.current.enclosure.is_some() {
            // What was said is of the other enclosure.
            self.settings.link_3d = LinkSaid::default();
        }
        s.current = current;
        s.seen = Some(key);
    }

    /// Each frame in Panels: 2D Layout and 3D open the layout page of the enclosure meant, and 3D makes the exchange folder when its card
    /// comes into view.
    pub(crate) fn three_d_sync(&mut self) {
        if self.shell.state.workspace != Workspace::Panels || !self.project_open() {
            self.shell.panels.three_d.card = false;
            return;
        }
        self.three_d_read();
        let cur = &self.shell.panels.three_d.current;
        let (tab, on_layout, layout) = (self.shell.state.tab(), cur.on_layout, cur.layout);
        if matches!(tab, Tab::Layout | Tab::ThreeD)
            && !on_layout
            && self.shell.left_empty.is_none()
            && let Some(page) = layout
        {
            let _ = self.show_page(page);
        }
        let card = tab == Tab::ThreeD;
        if card && !self.shell.panels.three_d.card {
            self.make_exchange_folder();
        }
        self.shell.panels.three_d.card = card;
    }

    /// Make the exchange folder, with its list; why not is shown on the card.
    fn make_exchange_folder(&mut self) {
        let made = self.files.exchange.as_ref().map(Folder::ensure);
        if let Some(Err(e)) = made {
            self.settings.link_3d.error = Some(tr!("panels.three_d.folder_cannot_be_written", why = e).to_string());
        }
    }

    /// The exchange folder, and what the project shown is called in it: its id and its title.
    fn exchange(&mut self) -> Result<(Folder, ProjectId, String), AppError> {
        let folder = self.files.exchange.clone().ok_or_else(|| AppError::refused(tr!("panels.three_d.no_home_folder").to_string()))?;
        let p = self.project.clone().ok_or_else(|| AppError::refused(tr!("shell.ribbon.open_a_project").to_string()))?;
        let (id, title) = p
            .read(&mut self.cad.session, |p, _| {
                let title = p.ledger.document().project().info.title.as_ref().map(ToString::to_string);
                (p.id, title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| p.name.clone()))
            })
            .map_err(AppError::from)?;
        Ok((folder, id, title))
    }

    /// Export for 3D: the enclosure's file in the project's subfolder, then the list the 3D program's plugin shows.
    fn export_for_3d(&mut self, cur: &Current) -> Result<(), AppError> {
        let Some(enclosure) = cur.enclosure else { return Ok(()) };
        let (folder, id, title) = self.exchange()?;
        let path = folder.export_path(id, &title, enclosure, &cur.code);
        let ran = self.run_value("panelexport", json!({"location": cur.code, "path": path.to_string_lossy()}));
        self.said_3d(ran);
        folder.write_index().map(drop).map_err(|e| AppError::refused(tr!("panels.three_d.folder_cannot_be_written", why = e).to_string()))
    }

    /// Whether a Panels ribbon button can run now, and why not.
    pub(crate) fn panels_run_enabled(&mut self, run: PanelsRun) -> Result<(), Greyed> {
        if !self.project_open() {
            return Err(Greyed::from(tr!("shell.ribbon.open_a_project").to_string()));
        }
        self.three_d_read();
        let cur = self.shell.panels.three_d.current.clone();
        let read_only = || Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string()));
        let no_enclosure = || Err(Greyed::from(tr!("panels.three_d.pick_a_location_with_an_enclosure").to_string()));
        let row = self.shell.panels.picked().cloned();
        match run {
            PanelsRun::Manager => Ok(()),
            PanelsRun::Location => {
                if self.writable() {
                    Ok(())
                } else {
                    read_only()
                }
            }
            PanelsRun::Enclosure => match row {
                _ if !self.writable() => read_only(),
                None => Err(Greyed::from(tr!("panels.three_d.pick_a_location_first").to_string())),
                Some(r) if r.enclosure.is_some() => Err(Greyed::from(tr!("panels.three_d.this_location_has_an_enclosure_already").to_string())),
                Some(_) => Ok(()),
            },
            PanelsRun::Page => match row {
                _ if !self.writable() => read_only(),
                None => Err(Greyed::from(tr!("panels.three_d.pick_a_location_first").to_string())),
                Some(r) if r.page.is_some() => Err(Greyed::from(tr!("panels.three_d.this_enclosure_has_its_layout_page").to_string())),
                Some(_) => Ok(()),
            },
            PanelsRun::OnItsPage => match row {
                Some(r) if r.page.is_some() => Ok(()),
                _ => Err(Greyed::from(tr!("panels.three_d.pick_an_enclosure_with_a_layout").to_string())),
            },
            PanelsRun::Drawing => Ok(()),
            PanelsRun::Layout => {
                if cur.layout.is_some() {
                    Ok(())
                } else {
                    Err(Greyed::from(tr!("shell.ribbon.no_panel_page").to_string()))
                }
            }
            PanelsRun::Export if cur.enclosure.is_none() => no_enclosure(),
            PanelsRun::Export => Ok(()),
            PanelsRun::UpdateFrom3d | PanelsRun::Detach | PanelsRun::Follow if cur.enclosure.is_none() => no_enclosure(),
            PanelsRun::UpdateFrom3d | PanelsRun::Detach | PanelsRun::Follow if !self.writable() => read_only(),
            PanelsRun::UpdateFrom3d | PanelsRun::Detach | PanelsRun::Follow => {
                let why = match (run, cur.link) {
                    (PanelsRun::UpdateFrom3d, Some(LinkTo3d::Detached)) => tr!("panels.update_3d.is_detached"),
                    (PanelsRun::Detach | PanelsRun::Follow, None) => tr!("panels.update_3d.never_updated"),
                    (PanelsRun::Detach, Some(LinkTo3d::Detached)) => tr!("panels.update_3d.detached_already"),
                    (PanelsRun::Follow, Some(LinkTo3d::Follows)) => tr!("panels.update_3d.follows_already"),
                    _ => return Ok(()),
                };
                Err(Greyed::from(why.to_string()))
            }
        }
    }

    /// Run a Panels ribbon button.
    pub(crate) fn panels_run(&mut self, run: PanelsRun) {
        self.three_d_read();
        let cur = self.shell.panels.three_d.current.clone();
        let row = self.shell.panels.picked().cloned();
        let todo = match run {
            PanelsRun::Manager => {
                self.shell.state.set_tab(Tab::PanelsManager);
                None
            }
            PanelsRun::Location => {
                self.open_structure(Some(ecad_electrical::locations::designations::Aspect::Location));
                None
            }
            PanelsRun::Drawing => {
                self.shell.state.set_tab(Tab::ThreeD);
                None
            }
            PanelsRun::Layout => {
                self.shell.state.set_tab(Tab::Layout);
                if let Some(page) = cur.layout {
                    let _ = self.show_page(page);
                }
                None
            }
            PanelsRun::OnItsPage => {
                if let Some((page, _)) = row.and_then(|r| r.page) {
                    self.shell.state.set_tab(Tab::Layout);
                    let _ = self.show_page(page);
                }
                None
            }
            PanelsRun::Enclosure => row.map(|r| ("enclosure", json!({"location": r.code}))),
            PanelsRun::Page => row.map(|r| ("newpage", json!({"location": r.code}))),
            PanelsRun::Export => {
                if let Err(e) = self.export_for_3d(&cur) {
                    self.settings.link_3d.error = Some(e.to_string());
                }
                None
            }
            PanelsRun::UpdateFrom3d | PanelsRun::Detach | PanelsRun::Follow => {
                if let Some(e) = cur.enclosure {
                    match run {
                        PanelsRun::Detach => self.link_to_3d(e, &cur.code, LinkTo3d::Detached),
                        PanelsRun::Follow => self.link_to_3d(e, &cur.code, LinkTo3d::Follows),
                        _ => self.update_from_3d(e, &cur.code),
                    }
                }
                None
            }
        };
        if let Some((command, params)) = todo {
            let ran = self.run_value(command, params);
            self.said_3d(ran);
        }
    }

    /// Say what a command of Panels did: its message on the page it names, else the page shown; a refusal as it is.
    fn said_3d(&mut self, ran: Result<Value, AppError>) {
        match ran {
            Ok(v) => {
                let page = v.get("page").and_then(|p| serde_json::from_value::<PageId>(p.clone()).ok()).or(self.panel.active);
                let message = v.get("message").and_then(Value::as_str).map(str::to_string);
                self.settings.link_3d = LinkSaid { error: None, result: page.zip(message) };
            }
            Err(e) => self.settings.link_3d.error = Some(e.to_string()),
        }
    }

    /// The link to 3D for the enclosure's form on its layout page, read before the form is drawn: `None` for a panel that never took an
    /// update and has no drawing waiting, and in Panels ▸ 3D, where the card says it.
    pub(crate) fn sync_form_3d(&mut self) {
        self.shell.panels.three_d.on_form = None;
        // Panels ▸ 3D has the card for it.
        if self.shell.state.tab() != Tab::Layout {
            return;
        }
        let Some((id, code, page)) = self.panel_page_enclosure().map(|(id, v)| (id, v.code.clone(), v.page)) else { return };
        self.three_d_read();
        let cur = self.shell.panels.three_d.current.clone();
        if cur.enclosure != Some(id) {
            return;
        }
        let state = self.state_from_3d(id, &code);
        if cur.link.is_none() && !matches!(state, State::Waiting { .. } | State::Unusable { .. }) {
            return;
        }
        let tab = &self.settings.link_3d;
        let done = tab.result.clone().filter(|(p, _)| *p == page).map(|(_, r)| Said::Done(r));
        let said = tab.error.clone().map(Said::Refused).or(done);
        self.shell.panels.three_d.on_form = Some(OnForm { state, link: cur.link, left_out: left_out_named(&cur.left_out), said });
    }

    /// Panels ▸ 3D: the card over the layout page's top right corner, with the state of the link; behind its **i**, what the tab is
    /// for, the steps and the folder they go through.
    pub(crate) fn three_d_card(&mut self, ui: &mut egui::Ui, slots: &Slots) {
        let s = ecad_widgets::SHELL;
        if self.shell.no_page {
            crate::shell::fill(ui, slots.main, s.backdrop);
        }
        // Home and Settings cover the page and what stands over it.
        if self.shell.home.open || self.shell.settings_open {
            return;
        }
        let cur = self.shell.panels.three_d.current.clone();
        let result = self.settings.link_3d.result.clone().map(|(_, r)| r);
        let error = self.settings.link_3d.error.clone();
        let folder = self.files.exchange.as_ref().map(|f| f.root().display().to_string());
        let writable = self.writable();
        let link = cur.enclosure.filter(|_| folder.is_some()).map(|e| self.state_from_3d(e, &cur.code));
        let looking = self.shell.panels.from_3d.is_looking();
        let room = tool_card::room(slots, slots.main, Spot::TopRight);
        let w = CARD_W.min(room.width());
        let state = &mut self.shell.panels.three_d;
        let height = state.height.unwrap_or(CARD_H);
        let at = tool_card::place(room, Spot::TopRight, room.min, egui::vec2(w, height));
        let mut ask = None;
        let area = egui::Area::new(egui::Id::unique(CARD)).order(egui::Order::Middle).fixed_pos(at).constrain(false).movable(false);
        area.show(&ui.ctx().clone(), |ui| {
            let shown = crate::shell::placing::popover_frame().show(ui, |ui| {
                ui.set_width(w - 2.0 * space::L);
                ui.set_clip_rect(Rect::from_min_size(at, egui::vec2(w, height)));
                let text = |ui: &mut egui::Ui, words: &str, style, ink| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(words).font(crate::shell::bar::font(ui, style)).color(ecad_widgets::color(ink))).wrap(),
                    );
                };
                let title = if cur.code.is_empty() {
                    tr!("panels.three_d.title").to_string()
                } else {
                    format!("{} \u{b7} {}", tr!("panels.three_d.title"), cur.code)
                };
                let title = egui::RichText::new(title).font(crate::shell::bar::font(ui, ui_type::TITLE)).color(ecad_widgets::color(s.text));
                ui.horizontal(|ui| {
                    let room = egui::vec2(ui.available_width() - size::ICON_BUTTON - space::S, size::ICON_BUTTON);
                    ui.allocate_ui_with_layout(room, egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(room.x);
                        ui.add(egui::Label::new(title).truncate());
                    });
                    let i = ui.add(ecad_widgets::prim::IconButton::new(Icon::Info, tr!("panels.three_d.about")).selected(state.about).soft());
                    ecad_widgets::prim::author_id(&i, ABOUT);
                    if i.clicked() {
                        state.about = !state.about;
                    }
                });
                ui.add_space(space::S);
                if cur.enclosure.is_none() {
                    text(ui, tr!("panels.three_d.no_enclosure_yet_give_a_location"), ui_type::BODY, s.text_2);
                    return;
                }
                if let Some(link) = &link {
                    let (tone, words) = link.words();
                    ui.horizontal(|ui| {
                        let pill = ecad_widgets::panel::status_pill(ui, tone, &words, &words);
                        ecad_widgets::prim::author_id(&pill, STATE);
                        let (label, id, run) = match link {
                            State::Detached => (tr!("panels.update_3d.follow"), FOLLOW, PanelsRun::Follow),
                            _ => (tr!("cmd.panelfrom3d"), UPDATE, PanelsRun::UpdateFrom3d),
                        };
                        let button = ecad_widgets::prim::Button::new(label).small();
                        let button = match (writable, looking) {
                            (false, _) => button.disabled(crate::text::label(crate::commands::actions::READ_ONLY)),
                            (_, true) => button.disabled(tr!("panels.update_3d.state_looking")),
                            _ if matches!(link, State::Waiting { .. }) => button.kind(ecad_widgets::prim::Kind::Primary),
                            _ => button,
                        };
                        let r = ui.add(button);
                        ecad_widgets::prim::author_id(&r, id);
                        ask = r.clicked().then_some(run);
                    });
                    if let State::Unusable { why } = link {
                        text(ui, why, ui_type::SMALL, s.error);
                    }
                    if !cur.left_out.is_empty() {
                        ui.add_space(space::XS);
                        text(ui, tr!("panels.update_3d.left_out_last"), ui_type::SMALL, s.text_2);
                        for l in left_out_named(&cur.left_out) {
                            text(ui, &l, ui_type::SMALL, s.text);
                        }
                    }
                }
                if folder.is_none() {
                    text(ui, tr!("panels.three_d.no_home_folder"), ui_type::SMALL, s.error);
                }
                if let Some(r) = result.as_ref().filter(|_| error.is_none()) {
                    ecad_widgets::live::announce_new(ui.ctx(), "ecad.panels.3d", r);
                    ui.add_space(space::S);
                    text(ui, r, ui_type::SMALL, s.ok);
                }
                if let Some(e) = &error {
                    ecad_widgets::live::announce_new(ui.ctx(), "ecad.panels.3d", e);
                    ui.add_space(space::S);
                    text(ui, e, ui_type::SMALL, s.error);
                }
                if !state.about {
                    return;
                }
                ui.add_space(space::S);
                ui.separator();
                text(ui, tr!("panels.update_3d.a_panel_is_laid_out"), ui_type::BODY, s.text_2);
                ui.add_space(space::M);
                for step in [tr!("panels.three_d.step_export"), tr!("panels.three_d.step_solidcraft"), tr!("panels.update_3d.step_update")] {
                    text(ui, step, ui_type::BODY_EMPHASIS, s.text);
                    ui.add_space(space::XS);
                }
                ui.add_space(space::S);
                if let Some(path) = &folder {
                    text(ui, tr!("panels.three_d.folder"), ui_type::SMALL, s.text_2);
                    ui.add_space(space::XS);
                    ui.horizontal(|ui| {
                        let room = w - 2.0 * space::L - COPY_W;
                        let mut shown = path.clone();
                        let label = tr!("panels.three_d.folder");
                        ecad_widgets::control::TextEntry::new(&mut shown, label).author_id(FOLDER_PATH).read_only(true).width(room).show(ui);
                        if ui.add(ecad_widgets::prim::Button::new(tr!("commands.actions.copy")).small()).clicked() {
                            ui.ctx().copy_text(path.clone());
                        }
                    });
                    ui.add_space(space::XS);
                    text(ui, tr!("panels.three_d.approve_once"), ui_type::SMALL, s.text_2);
                }
            });
            // The card is as high as what it says; a line that comes or goes moves its edges on the next frame.
            let drawn = shown.response.rect.height();
            if state.height != Some(drawn) {
                state.height = Some(drawn);
                ui.ctx().request_repaint();
            }
        });
        if let Some(run) = ask {
            self.panels_run(run);
        }
    }
}
