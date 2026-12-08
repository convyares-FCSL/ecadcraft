//! Panels ▸ 3D: the drawing that comes back from a 3D program. A panel is drawn one of two ways: in ECAD on its
//! layout page (Panels ▸ Layout), or sent to a 3D program and its 2D drawing placed on a page of its own. That
//! page is shown here, with the tools that annotate it (tags, dimensions, notes), not in Draw. An enclosure
//! with no drawing yet shows a card that says the two steps and holds the two file paths; the steps
//! themselves are the ribbon's **Export for 3D** and **Place drawing**.
//!
//! # Semantics
//! - The enclosure meant is the one of the page shown (its layout page or its drawing); with neither, the one
//!   picked in Panels ▸ Panels, else the first.
//! - Choosing the 3D tab on a layout page opens the enclosure's drawing when it has one; choosing Layout on a
//!   drawing opens the enclosure's layout page. A page opened any other way picks its own tab.
//! - The paths start as `<project folder>/<code>.panel.json` and `<code>.dxf` and are kept as typed while the
//!   same enclosure is meant.

use ecad_model::{EnclosureId, PageId};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect};
use serde_json::json;

use crate::commands::ribbon::PanelsRun;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::shell::{Tab, Workspace};

/// The card's two files: where Export for 3D writes, and the drawing Place drawing reads.
pub const EXPORT_PATH: &str = "ecad.panels.3d.export_path";
pub const DRAWING_PATH: &str = "ecad.panels.3d.drawing_path";
const CARD: &str = "ecad.panels.3d.card";
const CARD_W: f32 = 640.0;
const CARD_H: f32 = 360.0;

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
    pub(crate) export_path: String,
    pub(crate) drawing_path: String,
    /// The enclosure the paths were made for.
    paths_for: String,
    /// The project's folder, which a relative path is read from.
    folder: String,
    seen: Option<(u64, Option<PageId>, Option<EnclosureId>)>,
    pub(crate) current: Current,
    /// The tab last seen, to tell a tab the person chose from one a page chose.
    tab: Option<Tab>,
}

impl ThreeD {
    /// Whether the drawing Place drawing reads is there: the 3D program writes it, nothing in ECAD does.
    fn drawing_made(&self) -> bool {
        let given = std::path::Path::new(&self.drawing_path);
        if given.is_relative() && !self.folder.is_empty() { std::path::Path::new(&self.folder).join(given).is_file() } else { given.is_file() }
    }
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
        let (current, folder) = p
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
                let current = Current {
                    enclosure,
                    code: enc.map(|(_, x)| panel::checks::code(doc, x)).unwrap_or_default(),
                    layout: enclosure.and_then(|e| panel::page_of(doc, e)),
                    drawing: match on {
                        On::Drawing => active,
                        _ => enclosure.and_then(|e| doc.underlays().values().find(|u| u.enclosure == Some(e)).map(|u| u.page)),
                    },
                    on,
                };
                let folder =
                    p.path.clone().and_then(|path| std::path::Path::new(&path).parent().map(|f| f.display().to_string())).unwrap_or_default();
                (current, folder)
            })
            .unwrap_or_default();
        let s = &mut self.shell.panels.three_d;
        if s.paths_for != current.code {
            let join = |name: String| if folder.is_empty() { name } else { format!("{folder}/{name}") };
            s.export_path = join(format!("{}.panel.json", current.code));
            s.drawing_path = join(format!("{}.dxf", current.code));
            s.paths_for.clone_from(&current.code);
        }
        s.current = current;
        s.folder = folder;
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
        self.shell.no_drawing = tab == Tab::ThreeD && cur.drawing.is_none();
    }

    /// Whether a Panels ribbon button can run now, and why not.
    pub(crate) fn panels_run_enabled(&mut self, run: PanelsRun) -> Result<(), Greyed> {
        if !self.project_open() {
            return Err(Greyed::from(ecad_text_macros::tr!("shell.ribbon.open_a_project").to_string()));
        }
        self.three_d_read();
        let cur = self.shell.panels.three_d.current.clone();
        let read_only = || Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string()));
        let no_enclosure = || Err(Greyed::from(ecad_text_macros::tr!("panels.three_d.pick_a_location_with_an_enclosure").to_string()));
        let row = self.shell.panels.picked().cloned();
        match run {
            PanelsRun::Manager => Ok(()),
            PanelsRun::Enclosure => match row {
                _ if !self.writable() => read_only(),
                None => Err(Greyed::from(ecad_text_macros::tr!("panels.three_d.pick_a_location_first").to_string())),
                Some(r) if r.enclosure.is_some() => {
                    Err(Greyed::from(ecad_text_macros::tr!("panels.three_d.this_location_has_an_enclosure_already").to_string()))
                }
                Some(_) => Ok(()),
            },
            PanelsRun::Page => match row {
                _ if !self.writable() => read_only(),
                None => Err(Greyed::from(ecad_text_macros::tr!("panels.three_d.pick_a_location_first").to_string())),
                Some(r) if r.page.is_some() => {
                    Err(Greyed::from(ecad_text_macros::tr!("panels.three_d.this_enclosure_has_its_layout_page").to_string()))
                }
                Some(_) => Ok(()),
            },
            PanelsRun::OnItsPage => match row {
                Some(r) if r.page.is_some() => Ok(()),
                _ => Err(Greyed::from(ecad_text_macros::tr!("panels.three_d.pick_an_enclosure_with_a_layout").to_string())),
            },
            PanelsRun::Drawing => Ok(()),
            PanelsRun::Layout => {
                if cur.layout.is_some() {
                    Ok(())
                } else {
                    Err(Greyed::from(ecad_text_macros::tr!("shell.ribbon.no_panel_page").to_string()))
                }
            }
            PanelsRun::Export if cur.enclosure.is_none() => no_enclosure(),
            PanelsRun::Export => Ok(()),
            PanelsRun::Place if cur.enclosure.is_none() => no_enclosure(),
            PanelsRun::Place | PanelsRun::Update if !self.writable() => read_only(),
            PanelsRun::Place => Ok(()),
            PanelsRun::Update if cur.on != On::Drawing => {
                Err(Greyed::from(ecad_text_macros::tr!("panels.three_d.open_a_drawing_from_3d_first").to_string()))
            }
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
            PanelsRun::Export => Some(("panelexport", json!({"location": cur.code, "path": self.shell.panels.three_d.export_path}))),
            PanelsRun::Place if !self.shell.panels.three_d.drawing_made() => {
                let tab = &mut self.settings.underlay_tab;
                tab.result = None;
                tab.error = Some(
                    ecad_text_macros::tr!("panels.three_d.no_drawing_at_path_yet", path = self.shell.panels.three_d.drawing_path.clone()).to_string(),
                );
                None
            }
            PanelsRun::Place => Some(("underlay", json!({"location": cur.code, "path": self.shell.panels.three_d.drawing_path}))),
            PanelsRun::Update => cur.drawing.map(|p| ("reloadunderlay", json!({"page": p.hex()}))),
        };
        if todo.is_some() {
            crate::inspector::underlay_page::run(self, todo);
        }
    }

    /// Panels ▸ 3D with no drawing to show: what the tab is for, the two steps and their files.
    pub(crate) fn three_d_card(&mut self, ui: &mut egui::Ui, main: Rect) {
        let s = ecad_widgets::SHELL;
        crate::shell::fill(ui, main, s.backdrop);
        let cur = self.shell.panels.three_d.current.clone();
        let result = self.settings.underlay_tab.result.clone().map(|(_, r)| r);
        let error = self.settings.underlay_tab.error.clone();
        let w = CARD_W.min(main.width() - 2.0 * space::XL).max(0.0);
        let card = Rect::from_center_size(main.center(), egui::vec2(w, CARD_H));
        let state = &mut self.shell.panels.three_d;
        crate::shell::in_rect(ui, card, CARD, |ui| {
            crate::workspace::panels::Stack::frame().show(ui, |ui| {
                ui.set_width(w - 2.0 * space::L);
                let text = |ui: &mut egui::Ui, words: &str, style, ink| {
                    ui.add(
                        egui::Label::new(egui::RichText::new(words).font(crate::shell::bar::font(ui, style)).color(ecad_widgets::color(ink))).wrap(),
                    );
                };
                let title = if cur.code.is_empty() {
                    ecad_text_macros::tr!("inspector.underlay_page.drawing_from_3d").to_string()
                } else {
                    format!("{} \u{b7} {}", ecad_text_macros::tr!("inspector.underlay_page.drawing_from_3d"), cur.code)
                };
                text(ui, &title, ui_type::TITLE, s.text);
                ui.add_space(space::S);
                if cur.enclosure.is_none() {
                    text(ui, ecad_text_macros::tr!("panels.three_d.no_enclosure_yet_give_a_location"), ui_type::BODY, s.text_2);
                    return;
                }
                text(ui, ecad_text_macros::tr!("panels.three_d.a_panel_is_drawn_in_ecad"), ui_type::BODY, s.text_2);
                ui.add_space(space::M);
                text(ui, ecad_text_macros::tr!("panels.three_d.1_export_for_3d_writes_this"), ui_type::BODY_EMPHASIS, s.text);
                ui.add_space(space::XS);
                ecad_widgets::control::TextEntry::new(&mut state.export_path, EXPORT_PATH).width(w - 2.0 * space::L).show(ui);
                ui.add_space(space::M);
                text(ui, ecad_text_macros::tr!("panels.three_d.2_place_drawing_reads_the_dxf"), ui_type::BODY_EMPHASIS, s.text);
                ui.add_space(space::XS);
                ecad_widgets::control::TextEntry::new(&mut state.drawing_path, DRAWING_PATH).width(w - 2.0 * space::L).show(ui);
                ui.add_space(space::M);
                text(ui, ecad_text_macros::tr!("panels.three_d.both_are_in_the_ribbon_in"), ui_type::SMALL, s.text_3);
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
    }
}
