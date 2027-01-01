//! **New title block**: its name, the title block it starts from, picked by its picture, or an empty one, and its paper.

use ecad_model::document::papers::presets;
use ecad_model::objects::title_block::TitleBlockLayout;
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::shell::app::App;
use crate::title_blocks::{Editor, TbWrite, list};

/// The dialog's stable id, and those of its controls.
pub const DIALOG: &str = "library.tb.new";
pub const NAME: &str = "library.tb.new.name";
pub const PAPER: &str = "library.tb.new.paper";
pub const CREATE: &str = "library.tb.new.create";
pub(crate) const CANCEL: &str = "library.tb.new.cancel";
/// What the command calls a block with nothing in it.
pub const EMPTY: &str = "blank";
const WIDTH: f32 = 560.0;
/// The pictures scroll past this height.
const PICTURES_H: f32 = 280.0;
const PICTURE_H: f32 = 40.0;
const NAME_W: f32 = 300.0;

/// The id of the picture that starts the new block from title block `id`, or from [`EMPTY`].
pub fn from_id(id: &str) -> String {
    format!("library.tb.new.from.{id}")
}

/// What is filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct NewBlock {
    name: String,
    /// The title block it starts from, or [`EMPTY`].
    from: String,
    /// 0 is the project's paper, then the [`presets`].
    paper: usize,
    /// Why it could not be made.
    refused: Option<String>,
}

impl NewBlock {
    /// Nothing filled in, starting from the title block that is open.
    pub(crate) fn from_open(ed: &Editor) -> Self {
        let from = ed.open.clone().unwrap_or_else(|| crate::title_blocks::BUILTIN_FRAME.to_string());
        NewBlock { name: String::new(), from, paper: 0, refused: None }
    }

    /// What the dialog asks for.
    fn body(&mut self, ui: &mut egui::Ui, ed: &Editor) {
        let label = tr!("history.panel.name");
        prim::property_row(ui, label, |ui| {
            TextEntry::new(&mut self.name, label)
                .author_id(NAME)
                .placeholder(tr!("title_blocks.new.named_by_its_paper"))
                .char_limit(ecad_model::objects::styles::MAX_NAME_CHARS)
                .width(NAME_W)
                .show(ui);
        });
        let label = tr!("title_blocks.new.paper");
        prim::property_row(ui, label, |ui| {
            let sizes: Vec<String> = presets().iter().map(|p| crate::settings::sheets::size_words(&p.name)).collect();
            let options: Vec<&str> = [tr!("title_blocks.new.the_projects")].into_iter().chain(sizes.iter().map(String::as_str)).collect();
            Select::new(&mut self.paper, &options, label).author_id(PAPER).width(NAME_W).show(ui);
        });
        ui.add_space(space::S);
        prim::body(ui, tr!("title_blocks.new.start_from"), true);
        let (w, h) = ecad_drawing_style::title_blocks::commands::BLANK_SIZE;
        let empty = TitleBlockLayout::blank(w, h);
        let blocks = ed.rows.iter().map(|r| (r.id.as_str(), crate::text::label(&r.name), r.layout.as_ref()));
        let offered: Vec<_> = blocks.chain([(EMPTY, tr!("title_blocks.new.an_empty_one"), &empty)]).collect();
        egui::ScrollArea::vertical().id_salt(DIALOG).max_height(PICTURES_H).show(ui, |ui| {
            let width = (ui.available_width() - space::S) / 2.0;
            for two in offered.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::S;
                    for (id, name, layout) in two {
                        let r = list::tile(ui, egui::vec2(width, PICTURE_H), ed, layout, (name, None), self.from == *id, &from_id(id));
                        if r.clicked() {
                            self.from = (*id).to_string();
                        }
                    }
                });
            }
        });
        if let Some(why) = &self.refused {
            prim::note(ui, why, Tone::Warning);
        }
    }
}

impl App {
    /// The dialog, while it is open.
    pub(crate) fn new_title_block(&mut self, ctx: &egui::Context) {
        let Some(mut new) = self.library.tb.new_block.take() else { return };
        let ed = &self.library.tb;
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("title_blocks.new.title"), DIALOG).width(WIDTH).show(
            ctx,
            |ui| new.body(ui, ed),
            |ui| {
                let create = action(ui, tr!("shell.home.create"), Kind::Primary, CREATE, None).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked();
                (create, cancel)
            },
        );
        let (create, cancel) = shown.footer;
        if cancel || shown.closed {
            return;
        }
        if create {
            let name = Some(new.name.trim().to_string()).filter(|n| !n.is_empty());
            let sheet = new.paper.checked_sub(1).and_then(|i| presets().get(i)).map(|p| p.name.clone());
            self.tb_run(TbWrite::New { from: new.from.clone(), sheet, name });
            // What the command said against it is said here, and the dialog stays.
            new.refused = self.library.tb.notice.take();
            if new.refused.is_none() {
                return;
            }
        }
        self.library.tb.new_block = Some(new);
    }
}
