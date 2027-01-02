//! The row over the block: its name, what can be done with it, the sheet it is shown on, and the zoom.

use ecad_model::document::papers::presets;
use ecad_model::document::sheet::SheetSpec;
use ecad_text_macros::tr;
use ecad_widgets::control::{InPlace, Select};
use ecad_widgets::prim::{Button, Kind};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::status_bar::{ZoomAsk, percent_of, zoom_pill};
use crate::title_blocks::canvas::CanvasState;
use crate::title_blocks::on_sheet::Lay;
use crate::title_blocks::{Act, Editor, list::gate};

/// Stable ids (author ids) that tests and the control channel find controls by.
pub const RENAME: &str = "library.tb.rename";
pub const COPY: &str = "library.tb.copy";
pub const DELETE: &str = "library.tb.delete";
/// The list of the sheets it can be shown on.
pub const SHOW_ON: &str = "library.tb.show_on";
/// The box the new name is typed in.
pub const NAME_BOX: &str = "library.tb.rename.name";
/// The row's height.
pub(crate) const HEIGHT: f32 = 40.0;
/// The least room the name keeps.
const NAME_W: f32 = 80.0;

/// Draw the row in `rect`, over a block shown at `scale` points a millimetre; what was asked of the zoom.
pub(crate) fn show(ui: &mut egui::Ui, rect: Rect, ed: &mut Editor, scale: f32, writable: bool, acts: &mut Vec<Act>) -> Option<ZoomAsk> {
    let s = ecad_widgets::SHELL;
    let y = rect.center().y;
    ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.panel));
    let zoom = percent_of(f64::from(scale));
    let fit = tr!("title_blocks.canvas.fit_the_title_block");
    let (pill, asked) = zoom_pill(ui, rect.right() - space::M, y, Some(zoom), fit, &mut ed.canvas.zoom_typed, None);
    let Some(d) = &ed.draft else { return asked };
    let (id, builtin) = (d.id.clone(), d.builtin);
    let name = crate::text::label(&d.now.name).to_string();

    // The buttons, laid out from the zoom to the left.
    let tools = Rect::from_min_max(pos2(rect.left() + space::M + NAME_W, rect.top()), pos2(pill.left() - space::M, rect.bottom()));
    let left = ui
        .scope_builder(egui::UiBuilder::new().max_rect(tools).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            show_on(ui, &mut ed.lay, &mut ed.canvas);
            let mut button = |words: &str, name: &str, kind: Kind, act: Act| {
                let r = ui.add(gate(Button::new(words).kind(kind).small(), writable));
                ecad_widgets::prim::author_id(&r, name);
                if r.clicked() && writable {
                    acts.push(act);
                }
            };
            if !builtin {
                button(tr!("commands.actions.delete"), DELETE, Kind::Secondary, Act::Delete(id.clone()));
            }
            let (copy, kind) =
                if builtin { (tr!("title_blocks.copy_to_edit"), Kind::Primary) } else { (tr!("commands.actions.copy"), Kind::Secondary) };
            button(copy, COPY, kind, Act::Copy(id.clone()));
            if !builtin {
                button(tr!("commands.actions.rename"), RENAME, Kind::Secondary, Act::Rename(id.clone()));
            }
            ui.min_rect().left()
        })
        .inner;

    // The name, or the box a new one is typed in.
    let from = rect.left() + space::M;
    let room = left - space::M - from;
    if let Some(mut text) = ed.renaming.take() {
        let at = Rect::from_center_size(pos2(from + room / 2.0, y), vec2(room, size::CONTROL));
        let box_id = egui::Id::unique(NAME_BOX);
        let chars = text.chars().count();
        let r = InPlace::new(&mut text, box_id, tr!("history.panel.name")).select(chars).show(ui, at);
        ecad_widgets::prim::author_id(&r, NAME_BOX);
        if r.lost_focus() {
            if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                acts.push(Act::Named(id, text.trim().to_string()));
            }
            InPlace::close(ui.ctx(), box_id);
        } else {
            ed.renaming = Some(text);
        }
    } else {
        let ink = ecad_widgets::color(s.text);
        let words = ecad_widgets::table::cells::fitted(ui, &name, ui_type::BODY_EMPHASIS, ink, room);
        ui.painter().galley(pos2(from, y - words.size().y / 2.0), words, ink);
    }
    asked
}

/// The width of the list of sheets.
const SHEETS_W: f32 = 132.0;

/// The sheet the block is shown on, picked from those with a name.
fn show_on(ui: &mut egui::Ui, lay: &mut Lay, canvas: &mut CanvasState) {
    let sheets: Vec<String> = presets().iter().map(|p| crate::settings::sheets::size_words(&p.name)).collect();
    let words: Vec<&str> = sheets.iter().map(String::as_str).collect();
    let now = lay.sheet.as_preset();
    let mut i = now.and_then(|n| presets().iter().position(|p| p.name == n.name)).unwrap_or(usize::MAX);
    let own = crate::settings::pages::sheet_words(&lay.sheet);
    let name = tr!("title_blocks.head.show_on");
    let r = Select::new(&mut i, &words, name).author_id(SHOW_ON).placeholder(&own).width(SHEETS_W).show(ui);
    if r.changed()
        && let Some(sheet) = presets().get(i).and_then(|p| SheetSpec::preset(&p.name))
    {
        lay.show_on = Some(sheet);
        canvas.fit();
    }
    ui.add_space(space::XS);
    ui.label(egui::RichText::new(name).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_2)));
    ui.add_space(space::S);
}
