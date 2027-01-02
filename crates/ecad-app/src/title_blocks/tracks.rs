//! The right panel for the column or the row picked on a ruler of the title block editor: where its size comes from, and making it two or joining
//! it to the one beside it.

use ecad_drawing_style::title_blocks::entry_of;
use ecad_model::Word as _;
use ecad_model::objects::title_block::{Axis, LayoutError, TitleBlockLayout, TrackSize};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, link, number_drag};
use ecad_widgets::prim::{Button, Checkbox, Radio, author_id};
use ecad_widgets::tokens::space;
use eframe::egui::{self, RichText};

use super::inspector::{built_in_note, grey, heading, length, section};
use super::{Act, Editor};
use crate::settings::standards_list::millimetres_text;

/// Stable ids (author ids).
pub const AS_DRAWN: &str = "library.tb.track.drawn";
pub const FROM_SETTINGS: &str = "library.tb.track.settings";
pub const WHAT_IS_LEFT: &str = "library.tb.track.left";
pub const SIZE: &str = "library.tb.track.size";
pub const VALUE: &str = "library.tb.track.value";
pub const CHANGE: &str = "library.tb.track.change";
pub const LEAST: &str = "library.tb.track.least";
pub const LEAST_MM: &str = "library.tb.track.least_mm";
pub const SPLIT: &str = "library.tb.track.split";
pub const JOIN: &str = "library.tb.track.join";

/// The least width a column that takes what is left is given first, mm.
const FIRST_LEAST_MM: f64 = 55.0;
/// How far what belongs to a choice stands in from it.
const IN: f32 = space::XL;

impl Editor {
    /// Change the columns or the rows of the block that is shown, in one undo step; or say why not.
    pub(super) fn change(&mut self, change: impl FnOnce(&TitleBlockLayout) -> Result<TitleBlockLayout, LayoutError>) {
        let Some(d) = self.draft.as_mut().filter(|d| !d.builtin) else { return };
        match change(d.block()) {
            Ok(now) if now != *d.block() => {
                d.step();
                *d.block_mut() = now;
                self.notice = None;
            }
            Ok(_) => {}
            Err(e) => self.notice = Some(crate::text::label(&e.to_string()).to_string()),
        }
    }
}

/// Draw the panel of the part picked.
pub(super) fn show(ui: &mut egui::Ui, ed: &mut Editor, (axis, i): (Axis, usize), acts: &mut Vec<Act>) {
    let Some(d) = ed.draft.as_ref() else { return };
    let (tracks, drawn, name, builtin) = (d.block().tracks(axis), d.block().size, d.now.name.clone(), d.builtin);
    let Some(track) = tracks.get(i).copied() else { return };
    let (unit, rows, count) = (ed.unit, axis == Axis::Rows, tracks.len());
    let fitted = ed.lay.fitted(&d.now.layout);
    let spans = if rows { &fitted.rows } else { &fitted.columns };
    let all = if rows { drawn.1 } else { drawn.0 };
    // The size of each where there is room, and on this sheet for the one that takes what is left.
    let asks: Vec<f64> = if spans.is_empty() { vec![all] } else { spans.iter().map(|s| s.asks.unwrap_or(s.size())).collect() };
    let as_drawn = tracks.get(i + 1).map_or(all, |t| t.from) - track.from;
    let out = spans.get(i).is_some_and(|s| s.is_out());

    // Columns are counted from the left, and rows from the top, as they are read.
    let (title, from) = if rows {
        (tr!("title_blocks.tracks.row_of", n = (count - i).to_string(), count = count.to_string()), tr!("title_blocks.tracks.from_the_top"))
    } else {
        (tr!("title_blocks.tracks.column_of", n = (i + 1).to_string(), count = count.to_string()), tr!("title_blocks.tracks.from_the_left"))
    };
    heading(ui, &title);
    grey(ui, &format!("{from} · {}", crate::text::label(&name)));
    if builtin {
        built_in_note(ui);
    }
    let settings: Vec<TrackSize> = TrackSize::ALL.iter().copied().filter(|t| t.is_of_row() == Some(rows)).collect();
    let from_settings = track.size.is_of_row().is_some();
    ui.add_enabled_ui(!builtin, |ui| {
        let what = if rows { tr!("settings.text_styles.height") } else { tr!("settings.sheets.width") };
        section(ui, what, "", |ui| {
            let choice = |ui: &mut egui::Ui, on: bool, words: &str, id: &str| {
                let r = Radio::new(on, words).show(ui);
                author_id(&r, id);
                r.clicked() && !on
            };
            if choice(ui, track.size == TrackSize::Drawn, tr!("inspector.layout_tab.as_drawn"), AS_DRAWN) {
                ed.change(|b| b.track_from(axis, i, TrackSize::Drawn, &asks));
            }
            if track.size == TrackSize::Drawn {
                indented(ui, |ui| {
                    let mut mm = as_drawn;
                    let r = number_drag(ui, length(&mut mm, unit, 0.5..=2400.0).update_while_editing(false));
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, what));
                    author_id(&r, SIZE);
                    if r.changed() {
                        ed.change(|b| b.track_drawn(axis, i, mm));
                    }
                });
            }
            if choice(ui, from_settings, tr!("title_blocks.tracks.from_settings"), FROM_SETTINGS)
                && let Some(first) = settings.first()
            {
                // The first that no other has yet.
                let free = settings.iter().find(|s| tracks.iter().all(|t| t.size != **s)).unwrap_or(first);
                ed.change(|b| b.track_from(axis, i, *free, &asks));
            }
            if from_settings {
                indented(ui, |ui| {
                    let words: Vec<&str> = settings.iter().map(|s| entry_of(*s).map_or("", |e| crate::text::label(e.label))).collect();
                    let mut k = settings.iter().position(|s| *s == track.size).unwrap_or(usize::MAX);
                    if Select::new(&mut k, &words, what).author_id(VALUE).show(ui).changed()
                        && let Some(size) = settings.get(k)
                    {
                        ed.change(|b| b.track_from(axis, i, *size, &asks));
                    }
                    ui.horizontal(|ui| {
                        let mm = ed.lay.sizes.as_ref().map_or(0.0, |s| s.length(track.size));
                        grey(ui, &millimetres_text(mm, unit));
                        let r = link(ui, tr!("title_blocks.tracks.change_in_settings"));
                        author_id(&r, CHANGE);
                        if let Some(e) = entry_of(track.size).filter(|_| r.clicked()) {
                            acts.push(Act::Setting(e.key));
                        }
                    });
                });
            }
            if choice(ui, track.size == TrackSize::Rest, tr!("title_blocks.tracks.takes_what_is_left"), WHAT_IS_LEFT) {
                ed.change(|b| b.track_from(axis, i, TrackSize::Rest, &asks));
            }
            if track.size == TrackSize::Rest {
                indented(ui, |ui| {
                    let sheet = crate::settings::pages::sheet_words(&ed.lay.sheet);
                    if out {
                        grey(ui, &tr!("title_blocks.tracks.no_room_on", sheet = sheet));
                    } else {
                        let mm = asks.get(i).copied().unwrap_or_default();
                        grey(ui, &tr!("title_blocks.tracks.size_on", size = millimetres_text((mm * 10.0).round() / 10.0, unit), sheet = sheet));
                    }
                    if !rows {
                        least(ui, ed, i, track.least);
                    }
                });
            }
        });
        let what = if rows { tr!("inspector.row") } else { tr!("title_blocks.tracks.column") };
        section(ui, what, "", |ui| {
            ui.horizontal(|ui| {
                let split = ui.add(Button::new(tr!("title_blocks.tracks.split")).small());
                author_id(&split, SPLIT);
                if split.clicked() {
                    ed.change(|b| b.track_split(axis, i, &asks));
                }
                let join = ui.add_enabled_ui(count > 1, |ui| ui.add(Button::new(tr!("cables.editor.remove")).small())).inner;
                author_id(&join, JOIN);
                if join.on_hover_text(tr!("title_blocks.tracks.remove_what")).clicked() {
                    ed.change(|b| b.track_joined(axis, i));
                    // The one it is part of now.
                    ed.canvas.track = Some((axis, i.saturating_sub(1)));
                }
            });
            // An edge beside a size from Settings is where that puts it.
            if !from_settings {
                grey(ui, tr!("title_blocks.tracks.drag_an_edge"));
            }
        });
    });
    if let Some(n) = &ed.notice {
        ui.label(RichText::new(n).small().color(ecad_widgets::color(ecad_widgets::SHELL.warning)));
    }
}

/// What belongs to the choice over it.
fn indented(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(IN);
        ui.vertical(body);
    });
}

/// Whether column `i` is left out below a width, and which.
fn least(ui: &mut egui::Ui, ed: &mut Editor, i: usize, now: Option<f64>) {
    let unit = ed.unit;
    ui.horizontal(|ui| {
        let (mut on, mut mm) = (now.is_some(), now.unwrap_or(FIRST_LEAST_MM));
        let tick = Checkbox::new(&mut on, tr!("title_blocks.tracks.left_out_below")).show(ui);
        author_id(&tick, LEAST);
        let typed = ui.add_enabled_ui(now.is_some(), |ui| number_drag(ui, length(&mut mm, unit, 0.5..=2400.0).update_while_editing(false))).inner;
        typed.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, now.is_some(), tr!("title_blocks.tracks.left_out_below")));
        author_id(&typed, LEAST_MM);
        if tick.changed() || typed.changed() {
            ed.change(|b| b.column_least(i, on.then_some(mm)));
        }
    });
}
