//! Panels ▸ 3D: the drawing that comes back from a 3D program. A panel is drawn one of two ways: in ECAD on its
//! layout page (Panels ▸ Layout), or sent to a 3D program and its 2D drawing placed on a page of its own. That
//! page is shown here, with the tools that annotate it (tags, dimensions, notes), not in Draw. An enclosure
//! with no drawing yet shows a card that says the steps and the exchange folder they go through
//! ([`ecad_engine::underlay::exchange_folder`]); the steps themselves are the ribbon's **Export for 3D** and **Place drawing**.
//!
//! # Semantics
//! - The enclosure meant is the one of the page shown (its layout page or its drawing); with neither, the one
//!   picked in Panels ▸ Panels, else the first.
//! - Choosing the 3D tab on a layout page opens the enclosure's drawing when it has one; choosing Layout on a
//!   drawing opens the enclosure's layout page. A page opened any other way picks its own tab.
//! - Nobody names a file: the export goes to the project's subfolder of the exchange folder, and the drawing is taken from
//!   there. Only a drawing from another program is chosen by hand, in a part of the card that starts closed.
//! - The exchange folder is made when the card comes into view and on export. The program says where it is
//!   ([`crate::shell::app::Files::exchange`]); without one, the card and the two buttons say so.

use ecad_engine::underlay::exchange_folder::Folder;
use ecad_model::{EnclosureId, PageId, ProjectId};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect};
use serde_json::json;

use crate::commands::ribbon::PanelsRun;
use crate::error::AppError;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::shell::{Tab, Workspace};

/// The stable ids (author ids) of the exchange folder's path and of the drawing chosen by hand.
pub const FOLDER_PATH: &str = "ecad.panels.3d.folder";
pub const DRAWING_PATH: &str = "ecad.panels.3d.drawing_path";
const DRAWING_SPEC: crate::shell::pick::PathSpec = crate::shell::pick::DXF_FILE;
const CARD: &str = "ecad.panels.3d.card";
const CARD_W: f32 = 640.0;
/// The card's height with the part for another program's drawing closed, and what that part adds.
const CARD_H: f32 = 470.0;
const BY_HAND_H: f32 = 76.0;
/// The room the Copy button takes beside the folder's path.
const COPY_W: f32 = 80.0;

/// What the page shown is to Panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum On {
    Layout,
    Drawing,
    #[default]
    Other,
}

/// The enclosure Panels ▸ 3D is about now.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Current {
    pub(crate) enclosure: Option<EnclosureId>,
    pub(crate) code: String,
    pub(crate) layout: Option<PageId>,
    pub(crate) drawing: Option<PageId>,
    pub(crate) on: On,
}

/// Panels ▸ 3D's state.
#[derive(Debug, Default)]
pub(crate) struct ThreeD {
    /// The drawing of another program, as chosen or typed.
    pub(crate) drawing_path: String,
    /// Whether the card's part for it is open.
    pub(crate) by_hand: bool,
    seen: Option<(u64, Option<PageId>, Option<EnclosureId>)>,
    pub(crate) current: Current,
    /// The tab last seen, to tell a tab the person chose from one a page chose.
    tab: Option<Tab>,
}

impl App {
    /// Whether the page shown is a drawing from 3D.
    pub(crate) fn page_from_3d(&mut self) -> bool {
        self.three_d_read();
        self.shell.panels.three_d.current.on == On::Drawing
    }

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
                    Some(ecad_model::PageKind::PanelLayout { enclosure, .. }) => Some((On::Layout, Some(*enclosure))),
                    _ => doc.underlay_on(pg).map(|(_, u)| (On::Drawing, u.enclosure)),
                });
                let (on, enclosure) = match of_page {
                    Some((on, e)) => (on, e),
                    None => (On::Other, picked.or_else(|| panel::enclosures(doc).next().map(|(e, _)| e))),
                };
                let enc = enclosure.and_then(|e| doc.enclosures().get(&e).map(|x| (e, x)));
                Current {
                    enclosure,
                    code: enc.map(|(_, x)| panel::checks::code(doc, x)).unwrap_or_default(),
                    layout: enclosure.and_then(|e| panel::page_of(doc, e)),
                    drawing: match on {
                        On::Drawing => active,
                        _ => enclosure.and_then(|e| doc.underlays().values().find(|u| u.enclosure == Some(e)).map(|u| u.page)),
                    },
                    on,
                }
            })
            .unwrap_or_default();
        let s = &mut self.shell.panels.three_d;
        if s.current.enclosure != current.enclosure {
            s.drawing_path.clear();
        }
        s.current = current;
        s.seen = Some(key);
    }

    /// Each frame in Panels: the page shown picks its tab when it changed; a tab the person chose opens its
    /// page. Says whether the 3D tab has no drawing to show.
    pub(crate) fn three_d_sync(&mut self, page_changed: bool) {
        if self.shell.state.workspace != Workspace::Panels || !self.project_open() {
            self.shell.no_drawing = false;
            self.shell.panels.three_d.tab = None;
            return;
        }
        self.three_d_read();
        let cur = self.shell.panels.three_d.current.clone();
        let tab = self.shell.state.tab();
        let chose = self.shell.panels.three_d.tab.is_some_and(|was| was != tab);
        if page_changed && !chose {
            match (cur.on, tab) {
                (On::Drawing, Tab::Layout) => self.shell.state.set_tab(Tab::ThreeD),
                (On::Layout, Tab::ThreeD) if cur.drawing.is_none() => {}
                (On::Layout, Tab::ThreeD) => self.shell.state.set_tab(Tab::Layout),
                _ => {}
            }
        } else {
            let go = match (tab, cur.on) {
                (Tab::ThreeD, On::Layout | On::Other) => cur.drawing,
                (Tab::Layout, On::Drawing | On::Other) => cur.layout,
                _ => None,
            };
            if let Some(page) = go.filter(|g| Some(*g) != self.panel.active) {
                let _ = self.show_page(page);
            }
        }
        let tab = self.shell.state.tab();
        self.shell.panels.three_d.tab = Some(tab);
        let card = tab == Tab::ThreeD && cur.drawing.is_none();
        if card && !self.shell.no_drawing {
            self.make_exchange_folder();
        }
        self.shell.no_drawing = card;
    }

    /// Make the exchange folder, with its list; why not is shown on the card.
    fn make_exchange_folder(&mut self) {
        let made = self.files.exchange.as_ref().map(Folder::ensure);
        if let Some(Err(e)) = made {
            self.settings.underlay_tab.error = Some(tr!("panels.three_d.folder_cannot_be_written", why = e).to_string());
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
        crate::inspector::underlay_page::run(self, Some(("panelexport", json!({"location": cur.code, "path": path.to_string_lossy()}))));
        folder.write_index().map(drop).map_err(|e| AppError::refused(tr!("panels.three_d.folder_cannot_be_written", why = e).to_string()))
    }

    /// Place drawing: the drawing that came back for the enclosure, or the words of the command for one that has not.
    fn place_from_3d(&mut self, cur: &Current) -> Result<(), AppError> {
        let Some(enclosure) = cur.enclosure else { return Ok(()) };
        let (folder, id, title) = self.exchange()?;
        let path = folder.drawing(id, enclosure).unwrap_or_else(|| folder.expected_drawing(id, &title, enclosure, &cur.code));
        self.place_file(cur, &path.to_string_lossy());
        Ok(())
    }

    fn place_file(&mut self, cur: &Current, path: &str) {
        crate::inspector::underlay_page::run(self, Some(("underlay", json!({"location": cur.code, "path": path}))));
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
            PanelsRun::Place if cur.enclosure.is_none() => no_enclosure(),
            PanelsRun::Place | PanelsRun::Update if !self.writable() => read_only(),
            PanelsRun::Place => Ok(()),
            PanelsRun::Update if cur.on != On::Drawing => Err(Greyed::from(tr!("panels.three_d.open_a_drawing_from_3d_first").to_string())),
            PanelsRun::Update => Ok(()),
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
            PanelsRun::Export | PanelsRun::Place => {
                let done = if run == PanelsRun::Export { self.export_for_3d(&cur) } else { self.place_from_3d(&cur) };
                if let Err(e) = done {
                    self.settings.underlay_tab.error = Some(e.to_string());
                }
                None
            }
            PanelsRun::Update => cur.drawing.map(|p| ("reloadunderlay", json!({"page": p.hex()}))),
        };
        if todo.is_some() {
            crate::inspector::underlay_page::run(self, todo);
        }
    }

    /// Panels ▸ 3D with no drawing to show: what the tab is for, the steps and the folder they go through.
    pub(crate) fn three_d_card(&mut self, ui: &mut egui::Ui, main: Rect) {
        let s = ecad_widgets::SHELL;
        crate::shell::fill(ui, main, s.backdrop);
        let cur = self.shell.panels.three_d.current.clone();
        let result = self.settings.underlay_tab.result.clone().map(|(_, r)| r);
        let error = self.settings.underlay_tab.error.clone();
        let folder = self.files.exchange.as_ref().map(|f| f.root().display().to_string());
        let writable = self.writable();
        let w = CARD_W.min(main.width() - 2.0 * space::XL).max(0.0);
        let state = &mut self.shell.panels.three_d;
        let height = CARD_H + if state.by_hand { BY_HAND_H } else { 0.0 };
        let card = Rect::from_center_size(main.center(), egui::vec2(w, height));
        let mut place = false;
        crate::shell::in_rect(ui, card, CARD, |ui| {
            crate::workspace::panels::Stack::frame().show(ui, |ui| {
                ui.set_width(w - 2.0 * space::L);
                let text = |ui: &mut egui::Ui, words: &str, style, ink| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(words).font(crate::shell::bar::font(ui, style)).color(ecad_widgets::color(ink))).wrap(),
                    );
                };
                let title = if cur.code.is_empty() {
                    tr!("inspector.underlay_page.drawing_from_3d").to_string()
                } else {
                    format!("{} \u{b7} {}", tr!("inspector.underlay_page.drawing_from_3d"), cur.code)
                };
                text(ui, &title, ui_type::TITLE, s.text);
                ui.add_space(space::S);
                if cur.enclosure.is_none() {
                    text(ui, tr!("panels.three_d.no_enclosure_yet_give_a_location"), ui_type::BODY, s.text_2);
                    return;
                }
                text(ui, tr!("panels.three_d.a_panel_is_drawn_in_ecad"), ui_type::BODY, s.text_2);
                ui.add_space(space::M);
                for step in [tr!("panels.three_d.step_export"), tr!("panels.three_d.step_solidcraft"), tr!("panels.three_d.step_place")] {
                    text(ui, step, ui_type::BODY_EMPHASIS, s.text);
                    ui.add_space(space::XS);
                }
                ui.add_space(space::S);
                match &folder {
                    Some(path) => {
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
                    None => text(ui, tr!("panels.three_d.no_home_folder"), ui_type::SMALL, s.error),
                }
                ui.add_space(space::M);
                let part = egui::CollapsingHeader::new(
                    egui::RichText::new(tr!("panels.three_d.another_program")).font(crate::shell::bar::font(ui, ui_type::SMALL)),
                )
                .id_salt("ecad.panels.3d.by_hand")
                .show(ui, |ui| {
                    let room = ui.available_width();
                    crate::shell::pick::path_field(ui, &mut state.drawing_path, DRAWING_PATH, DRAWING_SPEC, Some(room));
                    ui.add_space(space::XS);
                    let button = ecad_widgets::prim::Button::new(tr!("panels.three_d.place_this")).small();
                    let button = match (writable, state.drawing_path.trim().is_empty()) {
                        (false, _) => button.disabled(crate::text::label(crate::commands::actions::READ_ONLY)),
                        (_, true) => button.disabled(tr!("panels.three_d.choose_the_dxf_first")),
                        _ => button,
                    };
                    place = ui.add(button).clicked();
                });
                state.by_hand = part.fully_open() || part.body_returned.is_some();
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
            });
        });
        if place {
            let path = self.shell.panels.three_d.drawing_path.trim().to_string();
            self.place_file(&cur, &path);
        }
    }
}
