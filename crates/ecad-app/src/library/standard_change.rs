//! The question before the project's standard changes: another standard is picked, or a group of one of its layers counts or does not. It says
//! what becomes another value, and shows a place of the project's own drawing as it is and as it would be.
//!
//! Nothing is asked when nothing changes: then it is done. What is asked is worked out once, when the dialog opens.

use ecad_drawing_style::REGISTRY;
use ecad_electrical::libraries::says;
use ecad_engine::libraries::Shelf;
use ecad_engine::libraries::standard::{self, Librarygroup, LibrarygroupParams, Librarystandard, LibrarystandardParams, Reach};
use ecad_engine::pages::preview::{PreviewImage, PreviewView, preview_drawing_of, rasterise};
use ecad_engine::{Project, ProjectError};
use ecad_model::{Document, LibraryGroup, LibraryId, Op, PageId, Pt, Subject, Word as _};
use ecad_text_macros::{en, tr};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind};
use ecad_widgets::table::{Cell, Column, Width};
use ecad_widgets::tokens::{line, size, space};
use eframe::egui::{self, TextureHandle, vec2};

use super::in_project::{name_of, value_of};
use super::libraries::{Rows, Sheet, group_name, rows_h, small};
use crate::shell::app::App;

/// Stable ids (author ids).
pub const DIALOG: &str = "ecad.standard_change";
pub const CHANGES: &str = "ecad.standard_change.changes";
pub const DO: &str = "ecad.standard_change.do";
pub const CANCEL: &str = "ecad.standard_change.cancel";

/// How many rows of the table are in view.
const ROWS: usize = 8;
/// The width of the dialog, and the height of a picture in it.
const WIDTH: f32 = 640.0;
const PICTURE_H: f32 = 150.0;
/// How much of the drawing a picture shows, across, in millimetres.
const ACROSS: f64 = 46.0;

/// What a person asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Wanted {
    /// This library as the project's standard.
    Standard(LibraryId),
    /// A group of a layer, counted or not.
    Group { library: LibraryId, group: LibraryGroup, on: bool },
}

impl Wanted {
    fn plan(&self, p: &Project) -> Result<(Vec<Op>, String), ProjectError> {
        match self {
            Wanted::Standard(id) => standard::picking(p, *id),
            Wanted::Group { library, group, on } => standard::counting(p.ledger.document(), *library, *group, *on),
        }
    }
}

/// A question asked.
pub(crate) struct Ask {
    wanted: Wanted,
    title: String,
    /// The word of the button that does it.
    go: &'static str,
    changes: Sheet,
    /// What is said under the table.
    notes: String,
    /// The project's drawing now and after, where it looks different.
    pictures: Option<[TextureHandle; 2]>,
    error: Option<String>,
}

impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ask").field("wanted", &self.wanted).finish_non_exhaustive()
    }
}

/// What a question needs of the project.
struct Worked {
    name: String,
    cells: Vec<Vec<Cell>>,
    reach: Reach,
    images: Option<[PreviewImage; 2]>,
}

/// A place of the drawing to show: a symbol of a device on the page `shown`, or on the first page that has one.
fn place_to_show(doc: &Document, shown: Option<PageId>) -> Option<(PageId, Pt)> {
    let of = |page: PageId| {
        let here = doc.representations().values().filter(|r| r.page == page && matches!(r.subject, Subject::Device(_)));
        let here = here.filter(|r| r.items.iter().any(|i| doc.items().contains_key(i)));
        here.min_by_key(|r| r.items.iter().min().copied()).and_then(|r| Some((page, ecad_electrical::references::devices::classify::anchor(doc, r)?)))
    };
    shown.into_iter().chain(doc.page_order().iter().copied()).find_map(of)
}

/// The place `at` of `doc`, as it prints.
fn image(p: &Project, doc: &Document, at: (PageId, Pt), px: f32) -> Option<PreviewImage> {
    let paper = &ecad_model::palette::sheet::PAPER;
    let d = preview_drawing_of(doc, at.0, p.images_for(doc, &[at.0]), p.tolerance, paper).ok()?;
    let side = |points: f32| (points * px).round().clamp(1.0, 4096.0) as u32;
    let (w, h) = (side((WIDTH - space::S) / 2.0), side(PICTURE_H));
    let across = ACROSS * ecad_model::document::sheet::unit_scale(doc.settings().length_unit);
    let per_mm = f64::from(w) / ACROSS;
    let ground = [paper.sheet.r, paper.sheet.g, paper.sheet.b];
    rasterise(&d, PreviewView::around(at.1, across, w, h), w, h, ground, per_mm as f32).ok()
}

/// What `wanted` would change; `None` when that is nothing.
fn work(p: &Project, shelf: &Shelf, wanted: &Wanted, shown: Option<PageId>, px: f32) -> Result<Option<Worked>, ProjectError> {
    let (ops, _) = wanted.plan(p)?;
    let now = p.ledger.document();
    let mut after = now.clone();
    for op in &ops {
        op.apply(&mut after).map_err(|e| ProjectError::refused(e.to_string()))?;
    }
    let reach = says::reach(&REGISTRY, now, &after);
    if ops.is_empty() || (reach.changes.is_empty() && matches!(wanted, Wanted::Group { .. })) {
        return Ok(None);
    }
    let built_in = || tr!("settings.style_catalogues.badge_built_in").to_string();
    let row = |c: &says::Change| {
        let from = c.from.and_then(|id| after.libraries().get(&id)).map_or_else(built_in, |l| l.name.to_string());
        let shown = |doc: &Document, v: Option<&String>| v.map_or_else(built_in, |v| value_of(doc, shelf, &c.what, v));
        vec![Cell::Text(name_of(now, &c.what)), Cell::read(shown(now, c.now.as_ref())), Cell::Text(shown(&after, c.after.as_ref())), Cell::read(from)]
    };
    let cells = reach.changes.iter().map(row).collect();
    let images = place_to_show(now, shown).and_then(|at| Some([image(p, now, at, px)?, image(p, &after, at, px)?])).filter(|[a, b]| a != b);
    let library = match wanted {
        Wanted::Standard(id) | Wanted::Group { library: id, .. } => id,
    };
    let name = after.libraries().get(library).map(|l| l.name.to_string()).unwrap_or_default();
    Ok(Some(Worked { name, cells, reach, images }))
}

impl App {
    /// Asks before `wanted` is done; done at once where nothing of the project becomes another thing.
    fn ask_standard(&mut self, ctx: &egui::Context, wanted: Wanted) {
        let (px, shelf) = (ctx.pixels_per_point(), self.library.libraries.shelf.clone());
        let worked = self.project.clone().and_then(|p| {
            p.read(&mut self.cad.session, |p, _| {
                let shown = p.active_page();
                work(p, &shelf, &wanted, shown, px)
            })
            .ok()
        });
        let w = match worked {
            None => return,
            Some(Err(e)) => return self.show_error(e.to_string()),
            Some(Ok(None)) => {
                if let Some(e) = self.change_standard(&wanted) {
                    self.show_error(e);
                }
                return;
            }
            Some(Ok(Some(w))) => w,
        };
        let (title, go) = match &wanted {
            Wanted::Standard(_) => (tr!("libraries.use_standard", name = w.name.clone()), tr!("libraries.use_it")),
            Wanted::Group { group, on, .. } => {
                let group = group_name((*group).into()).to_string();
                if *on {
                    (tr!("libraries.turn_on_group", group = group, name = w.name.clone()), tr!("libraries.turn_on"))
                } else {
                    (tr!("libraries.turn_off_group", group = group, name = w.name.clone()), tr!("shell.cards.turn_off"))
                }
            }
        };
        let mut changes = Sheet::new(CHANGES, en!("libraries.what_changes"));
        let cols = [
            (en!("libraries.what_changes"), 230.0),
            (en!("shell.compare.now"), 130.0),
            (en!("libraries.after"), 130.0),
            (en!("cables.list.from"), 0.0),
        ];
        let col = |(i, (title, w)): (usize, (&'static str, f32))| {
            Column::read(u16::try_from(i).unwrap_or_default(), title, if w > 0.0 { Width::Initial(w) } else { Width::Remainder }).unsorted()
        };
        changes.put(Rows::new(cols.into_iter().enumerate().map(col).collect(), w.cells));
        let mut notes = Vec::new();
        if w.reach.same > 0 {
            notes.push(tr!("libraries.n_same_in_both", n = w.reach.same as u64));
        }
        if w.reach.kept > 0 {
            notes.push(tr!("libraries.n_set_here_stay", n = w.reach.kept as u64));
        }
        notes.push(tr!("libraries.symbols_stay").to_string());
        let load = |name: &str, i: &PreviewImage| {
            let image = egui::ColorImage::from_rgba_premultiplied([i.width as usize, i.height as usize], &i.rgba);
            ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
        };
        let pictures = w.images.map(|[a, b]| [load("standard.now", &a), load("standard.after", &b)]);
        self.library.libraries.ask = Some(Box::new(Ask { wanted, title, go, changes, notes: notes.join(" "), pictures, error: None }));
    }

    /// Does it, as one step; the refusal.
    fn change_standard(&mut self, wanted: &Wanted) -> Option<String> {
        match wanted {
            Wanted::Standard(id) => self.run_typed::<Librarystandard>(&LibrarystandardParams { library: id.hex(), preview: None }),
            Wanted::Group { library, group, on } => {
                let params = LibrarygroupParams { library: library.hex(), group: group.word().to_string(), on: *on, preview: None };
                self.run_typed::<Librarygroup>(&params)
            }
        }
    }

    /// The dialog, while something is asked.
    pub(crate) fn standard_dialog(&mut self, ctx: &egui::Context) {
        if let Some(wanted) = self.library.libraries.wanted.take() {
            self.ask_standard(ctx, wanted);
        }
        let Some(mut ask) = self.library.libraries.ask.take() else { return };
        let (title, go) = (ask.title.clone(), ask.go);
        let shown = Dialog::new(egui::Id::unique(DIALOG), &title, DIALOG).width(WIDTH).show(
            ctx,
            |ui| ask.body(ui),
            |ui| {
                let done = action(ui, go, Kind::Primary, DO, None).clicked();
                (done, action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked())
            },
        );
        let (done, cancelled) = shown.footer;
        if done {
            ask.error = self.change_standard(&ask.wanted);
            if ask.error.is_none() {
                return;
            }
        }
        if !(cancelled || shown.closed) {
            self.library.libraries.ask = Some(ask);
        }
    }
}

impl Ask {
    fn body(&mut self, ui: &mut egui::Ui) {
        if let Some([now, after]) = &self.pictures {
            let each = vec2((WIDTH - space::S) / 2.0, PICTURE_H);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::S;
                for (words, picture) in [(tr!("shell.compare.now"), now), (tr!("libraries.after"), after)] {
                    ui.vertical(|ui| {
                        small(ui, words);
                        let r = ui.add(egui::Image::new(picture).fit_to_exact_size(each).alt_text(words));
                        let edge = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong));
                        ui.painter().rect_stroke(r.rect, 0.0, edge, egui::StrokeKind::Inside);
                    });
                }
            });
            ui.add_space(space::S);
        }
        let n = self.changes.rows.cells.len();
        if n > 0 {
            let most = (ui.ctx().content_rect().height() - PICTURE_H - 8.0 * size::CONTROL).max(rows_h(2));
            self.changes.show(ui, rows_h(n.min(ROWS)).min(most));
            ui.add_space(space::S);
        }
        small(ui, &self.notes);
        if let Some(e) = &self.error {
            prim::note(ui, e, prim::Tone::Error);
        }
    }
}
