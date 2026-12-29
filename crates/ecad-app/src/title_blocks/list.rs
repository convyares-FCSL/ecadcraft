//! The list at the left of the title block editor: every title block with its picture, the project's own apart from the
//! built-in ones, a search over them, and the forms for a new one and for a DXF.

use ecad_model::registry::styles::Layer;
use ecad_text_macros::tr;
use ecad_widgets::prim::{Button, Field, FieldKind};
use ecad_widgets::tokens::{line, radius, size, space, ui_type};
use eframe::egui::{self, Color32, Rect, Sense, Stroke, pos2, vec2};

use crate::settings::sheets::size_buttons;
use crate::shell::bar;
use crate::title_blocks::{Act, Editor, Row, TbWrite, picture};

/// Stable ids (author ids) that tests and the control channel find controls by.
pub const NEW: &str = "library.tb.list.new";
pub const SEARCH: &str = "library.tb.list.search";
pub(crate) const IMPORT_PATH: &str = "library.tb.list.import.path";
/// The size buttons: a new block from the built-in one, a blank one, an import's sheet.
const NEW_FROM: &str = "library.tb.list.new.sheet";
const NEW_BLANK: &str = "library.tb.list.new.blank";
const IMPORT_SHEET: &str = "library.tb.list.import.sheet";
pub(crate) const IMPORT_GO: &str = "library.tb.list.import.go";
/// What a right click on a card offers.
pub const MENU_RENAME: &str = "library.tb.menu.rename";
pub const MENU_COPY: &str = "library.tb.menu.copy";
pub const MENU_DELETE: &str = "library.tb.menu.delete";
/// The left column's width.
pub(crate) const LIST_W: f32 = 280.0;
/// A picture is as high as its block, between these.
const PICTURE_H: std::ops::RangeInclusive<f32> = 24.0..=90.0;
/// The two lines under a picture.
const WORDS_H: f32 = 36.0;

/// The id of the card of title block `id`.
pub fn card_id(id: &str) -> String {
    format!("library.tb.list.row.{id}")
}

fn c32(c: ecad_model::palette::Color) -> Color32 {
    ecad_widgets::color(c)
}

/// Draw the list in the column `col`.
pub(crate) fn show(ui: &mut egui::Ui, col: Rect, ed: &mut Editor, drafts_key: &str, writable: bool) -> Vec<Act> {
    let s = ecad_widgets::SHELL;
    let mut acts = Vec::new();
    ui.painter().rect_filled(col, 0.0, c32(s.backdrop));
    ui.painter().vline(col.right() - 0.5, col.y_range(), Stroke::new(line::HAIRLINE_PX, c32(s.line)));
    ui.scope_builder(egui::UiBuilder::new().max_rect(col.shrink(space::S)), |ui| {
        ui.spacing_mut().item_spacing.y = space::S;
        let head = vec2(ui.available_width(), size::SEARCH_FIELD);
        ui.allocate_ui_with_layout(head, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let new = ui.add(gate(Button::new(tr!("title_blocks.list.new")).small(), writable));
            ecad_widgets::prim::author_id(&new, NEW);
            if new.clicked() && writable {
                ed.new_menu = !ed.new_menu;
            }
            let words = tr!("title_blocks.list.search");
            let search = Field::new(&mut ed.query, FieldKind::Search, words).placeholder(words).width(ui.available_width()).show(ui);
            ecad_widgets::prim::author_id(&search, SEARCH);
        });
        new_form(ui, ed, &mut acts);
        import_form(ui, ed, &mut acts);
        let list = egui::ScrollArea::vertical().id_salt(crate::title_blocks::LIST).auto_shrink([false, false]).show(ui, |ui| {
            let query = ed.query.trim().to_lowercase();
            let groups = [
                (tr!("library.browser.this_project"), Layer::Project),
                (tr!("title_blocks.list.the_standard"), Layer::Standard),
                (tr!("settings.standards_list.built_in"), Layer::Builtin),
            ];
            for (heading, layer) in groups {
                let of_layer = |r: &&Row| r.layer == layer;
                let all = ed.rows.iter().filter(of_layer).count();
                if all == 0 && layer == Layer::Standard {
                    continue;
                }
                ui.label(egui::RichText::new(heading).font(bar::font(ui, ui_type::SMALL)).color(c32(s.text_2)));
                let found = |r: &&Row| query.is_empty() || crate::text::label(&r.name).to_lowercase().contains(&query);
                let mut any = false;
                for r in ed.rows.iter().filter(of_layer).filter(found) {
                    any = true;
                    card(ui, ed, r, drafts_key, writable, &mut acts);
                }
                if !any {
                    let words = if all == 0 { tr!("title_blocks.list.none_yet") } else { tr!("title_blocks.list.none_found") };
                    ui.label(egui::RichText::new(words).font(bar::font(ui, ui_type::SMALL)).color(c32(s.text_3)));
                }
                ui.add_space(space::S);
            }
        });
        let of = list.inner_rect;
        let list = ui.interact(of, egui::Id::unique(crate::title_blocks::LIST), Sense::hover());
        list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::List, true, tr!("library.browser.title_blocks")));
        ecad_widgets::prim::author_id(&list, crate::title_blocks::LIST);
    });
    acts
}

/// One title block: its picture, its name, and its paper and who uses it. A right click offers what the buttons over the
/// block do.
fn card(ui: &mut egui::Ui, ed: &Editor, r: &Row, drafts_key: &str, writable: bool, acts: &mut Vec<Act>) {
    let s = ecad_widgets::SHELL;
    let on = ed.open.as_deref() == Some(r.id.as_str());
    let width = ui.available_width();
    let inside = width - 2.0 * space::S;
    let picture_h = picture::height(&r.layout, inside).clamp(*PICTURE_H.start(), *PICTURE_H.end());
    let (rect, resp) = ui.allocate_exact_size(vec2(width, picture_h + WORDS_H + 2.0 * space::S + space::XS), Sense::click());
    let name = crate::text::label(&r.name);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    ecad_widgets::prim::author_id(&resp, &card_id(&r.id));
    if ui.is_rect_visible(rect) {
        let edge = Stroke::new(line::HAIRLINE_PX, c32(if on { s.accent } else { s.line }));
        let ground = if on {
            s.accent_soft
        } else if resp.hovered() {
            s.hover
        } else {
            s.raised
        };
        ui.painter().rect(rect, radius::ROW, c32(ground), edge, egui::StrokeKind::Inside);
        let at = Rect::from_min_size(rect.min + egui::Vec2::splat(space::S), vec2(inside, picture_h));
        picture::paint(ui, at, &r.layout, &ed.logos, ed.sample_data.as_ref());
        // A dot: it has changes that are not saved.
        let dot = !drafts_key.is_empty() && ed.drafts.has(drafts_key, &r.id) && !on;
        let name = if dot { format!("{name} \u{2022}") } else { name.to_string() };
        for (words, style, ink, y) in [(&name, ui_type::BODY_EMPHASIS, s.text, 0.0), (&r.line, ui_type::SMALL, s.text_2, 18.0)] {
            let words = ecad_widgets::table::cells::fitted(ui, words, style, c32(ink), inside);
            ui.painter().galley(pos2(at.left(), at.bottom() + space::XS + y), words, c32(ink));
        }
    }
    if resp.clicked() {
        acts.push(Act::Open(r.id.clone()));
    }
    resp.context_menu(|ui| menu(ui, r, writable, acts));
}

/// What a right click on a title block offers.
fn menu(ui: &mut egui::Ui, r: &Row, writable: bool, acts: &mut Vec<Act>) {
    let own = r.layer != Layer::Builtin;
    let mut offer = |id: &str, words: &str, on: bool, act: Act| {
        if !on {
            return;
        }
        let r = ui.add_enabled(writable, egui::Button::new(words));
        ecad_widgets::prim::author_id(&r, id);
        if r.clicked() {
            acts.push(act);
            ui.close();
        }
    };
    offer(MENU_RENAME, tr!("commands.actions.rename"), own, Act::Rename(r.id.clone()));
    offer(MENU_COPY, tr!("commands.actions.copy"), true, Act::Copy(r.id.clone()));
    offer("library.tb.menu.use", tr!("title_blocks.list.use_for_this_project"), true, Act::Run(TbWrite::Use(r.id.clone())));
    offer(
        "library.tb.menu.promote",
        tr!("settings.style_catalogues.promote_to_standard"),
        r.layer == Layer::Project,
        Act::Run(TbWrite::Promote(r.id.clone())),
    );
    offer(MENU_DELETE, tr!("commands.actions.delete"), own, Act::Delete(r.id.clone()));
}

/// The form for a new title block.
fn new_form(ui: &mut egui::Ui, ed: &mut Editor, acts: &mut Vec<Act>) {
    let s = ecad_widgets::SHELL;
    if ed.new_menu {
        egui::Frame::new().fill(c32(s.raised)).inner_margin(space::S).corner_radius(4.0).show(ui, |ui| {
            ui.label(egui::RichText::new(tr!("title_blocks.list.from_the_built_in_for")).small().color(c32(s.text_2)));
            if let Some(size) = size_buttons(ui, true, NEW_FROM, None) {
                acts.push(Act::Run(TbWrite::New { from: "sheet".into(), sheet: Some(size.into()), name: None }));
                ed.new_menu = false;
            }
            if ui.small_button(tr!("title_blocks.list.this_project_s_sheet")).clicked() {
                acts.push(Act::Run(TbWrite::New { from: "sheet".into(), sheet: None, name: None }));
                ed.new_menu = false;
            }
            ui.label(egui::RichText::new(tr!("title_blocks.list.blank_for")).small().color(c32(s.text_2)));
            if let Some(size) = size_buttons(ui, true, NEW_BLANK, None) {
                acts.push(Act::Run(TbWrite::New { from: "blank".into(), sheet: Some(size.into()), name: None }));
                ed.new_menu = false;
            }
        });
    }
}

/// The form for a title block from a DXF.
fn import_form(ui: &mut egui::Ui, ed: &mut Editor, acts: &mut Vec<Act>) {
    let s = ecad_widgets::SHELL;
    if let Some(ask) = ed.dxf.as_mut().filter(|a| a.logo_at.is_none()) {
        let mut go = false;
        let mut cancel = false;
        egui::Frame::new().fill(c32(s.raised)).inner_margin(space::S).corner_radius(4.0).show(ui, |ui| {
            ui.label(egui::RichText::new(tr!("title_blocks.list.import_a_title_block_from_a")).small().color(c32(s.text_2)));
            crate::shell::pick::path_field(ui, &mut ask.path, IMPORT_PATH, crate::shell::pick::DXF_FILE, None);
            if let Some(size) = size_buttons(ui, true, IMPORT_SHEET, Some(&ask.sheet)) {
                ask.sheet = size.into();
            }
            if let Some(e) = &ask.error {
                ui.label(egui::RichText::new(e).small().color(c32(s.error)));
            }
            ui.horizontal(|ui| {
                let b = ui.add(ecad_widgets::prim::Button::new(tr!("plc.list.import")).small().kind(ecad_widgets::prim::Kind::Primary));
                ecad_widgets::prim::author_id(&b, IMPORT_GO);
                go = b.clicked();
                cancel = ui.small_button(tr!("agent.undo_session.cancel")).clicked();
            });
        });
        if go {
            acts.push(Act::Run(TbWrite::Import { path: ask.path.trim().to_string(), sheet: ask.sheet.clone() }));
        }
        if cancel || go {
            ed.dxf = None;
        }
    }
}

/// `b`, disabled with the writes-off reason unless `on`.
pub fn gate(b: ecad_widgets::prim::Button<'_>, on: bool) -> ecad_widgets::prim::Button<'_> {
    if on { b } else { b.disabled(crate::text::label(crate::title_blocks::WRITES_OFF)) }
}
