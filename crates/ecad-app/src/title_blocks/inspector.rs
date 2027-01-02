//! The editor's right panel: per selection, Value (fields), Style (fields and
//! texts) and Box (every item), folding; with nothing selected, the block itself with Save and Discard.

use ecad_electrical::pages::frames;
use ecad_electrical::title_blocks::bind;
use ecad_model::document::sheet::unit_scale;
use ecad_model::look::TextKind;
use ecad_model::objects::title_block::{
    Align, Binding, BlockItem, BlockText, IfEmpty, Ink, LineWeight, MAX_TEXT_LINES, MAX_TEXT_MM, MIN_TEXT_MM, Newest, PageField, RevRows, TextDraw,
};
use ecad_model::{LengthUnit, UserFieldNo, Word as _};
use ecad_text_macros::tr;
use ecad_widgets::tokens::space;
use eframe::egui::{self, Color32, RichText};

use crate::settings::standards_list::{millimetres_text, typed_millimetres};
use crate::title_blocks::canvas::own_height;
use crate::title_blocks::draft::{self, Draft, snap};
use crate::title_blocks::fields::{Drops, PALETTE};
use crate::title_blocks::{Act, Editor, TbWrite};

/// Stable ids (author ids) that tests and the control channel find controls by.
pub const SOURCE: &str = "library.tb.inspector.value.source";
pub const IFEMPTY: &str = "library.tb.inspector.value.ifempty";
/// A field's caption: its own, a typed one or none; and the one that is typed.
pub const LABEL: &str = "library.tb.inspector.draw.label";
pub const LABEL_TEXT: &str = "library.tb.inspector.draw.label_text";
/// A text's size: a text style or a height; the style, a height that is offered, and one that is typed.
pub const SIZE_FROM: &str = "library.tb.inspector.draw.size_from";
pub const STYLE: &str = "library.tb.inspector.draw.style";
pub const HEIGHT: &str = "library.tb.inspector.draw.height";
pub const SIZE: &str = "library.tb.inspector.draw.size";
pub const BOLD: &str = "library.tb.inspector.draw.bold";
pub const LINES: &str = "library.tb.inspector.draw.lines";
pub const ALIGN: &str = "library.tb.inspector.draw.align";
pub const COLOUR: &str = "library.tb.inspector.draw.colour";
pub const TEXT: &str = "library.tb.inspector.draw.text";
/// The "If empty" text (Text…).
pub(crate) const IFEMPTY_TEXT: &str = "library.tb.inspector.value.ifempty_text";
pub const BOX: [&str; 4] = ["library.tb.inspector.box.x", "library.tb.inspector.box.y", "library.tb.inspector.box.w", "library.tb.inspector.box.h"];
pub const ROWS_FROM: &str = "library.tb.inspector.box.rows_from";
pub const ROWS: &str = "library.tb.inspector.box.rows";
pub const HEADER: &str = "library.tb.inspector.box.header";
pub(crate) const NEWEST: &str = "library.tb.inspector.box.newest";
pub(crate) const WEIGHT: &str = "library.tb.inspector.box.weight";
pub(crate) const MAKE_FIELD: &str = "library.tb.inspector.make_field";
pub const NAME: &str = "library.tb.block.name";
pub(crate) const BLOCK_SIZE: &str = "library.tb.block.size";
pub const LAYER: &str = "library.tb.block.layer";
pub const SAVE: &str = "library.tb.block.save";
pub const DISCARD: &str = "library.tb.block.discard";
pub const CONSEQUENCE: &str = "library.tb.block.consequence";

fn c32(c: ecad_model::palette::Color) -> Color32 {
    ecad_widgets::color(c)
}

pub(super) fn grey(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).small().color(c32(ecad_widgets::SHELL.text_3)));
}

/// `r` with the stable id `id` (its author id); a button is named by its own words.
fn with_id(r: egui::Response, id: &str) -> egui::Response {
    ecad_widgets::prim::author_id(&r, id);
    r
}

/// What a caption of a field is: the field's own, in the language of the drawings; what a person typed; or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caption {
    Own,
    Typed,
    None,
}

/// What the text style `of` is called where it is set, in Settings.
fn style_name(of: BlockText) -> &'static str {
    crate::settings::text_styles::label_of(match of {
        BlockText::Value => TextKind::TitleValue,
        BlockText::Caption => TextKind::TitleCaption,
        BlockText::Title => TextKind::TitleMain,
        BlockText::DrawingNumber => TextKind::TitleNumber,
        BlockText::PageNumber => TextKind::TitlePage,
        BlockText::Revision => TextKind::TitleRev,
    })
}

/// What is open, in large words.
pub(super) fn heading(ui: &mut egui::Ui, title: &str) {
    let font = ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::OBJECT);
    ui.label(RichText::new(title).font(font).color(c32(ecad_widgets::SHELL.text)));
}

/// That the block is built in.
pub(super) fn built_in_note(ui: &mut egui::Ui) {
    egui::Frame::new().fill(c32(ecad_widgets::SHELL.accent_soft)).inner_margin(space::S).corner_radius(4.0).show(ui, |ui| {
        ui.label(RichText::new(crate::text::label(crate::title_blocks::BUILTIN_NOTE)).small());
    });
}

/// A folding section with its one-line summary when folded.
pub(super) fn section(ui: &mut egui::Ui, title: &str, summary: &str, body: impl FnOnce(&mut egui::Ui)) {
    let id = ui.make_persistent_id(("library.tb.section", title));
    let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let open = state.is_open();
    state
        .show_header(ui, |ui| {
            ui.label(RichText::new(title).strong().color(c32(ecad_widgets::SHELL.text)));
            if !open {
                ui.label(RichText::new(summary).small().color(c32(ecad_widgets::SHELL.text_3)));
            }
        })
        .body(body);
}

/// The bindings of the Filled from list, grouped.
fn sources() -> Vec<(&'static str, Vec<(String, String)>)> {
    let mut groups: Vec<(&'static str, Vec<(String, String)>)> = Vec::new();
    for row in PALETTE.iter() {
        if let Drops::Fields(f) = row.drops {
            let group = match row.chip {
                "project" => tr!("inspector.checks_tab.project"),
                "page" => tr!("cables.detail.page"),
                "revision" => tr!("publish.revision"),
                "people" => tr!("title_blocks.inspector.people"),
                _ => tr!("title_blocks.inspector.print"),
            };
            for (b, _) in f {
                let name = Binding::parse(b).map(|x| bind::name(&x)).unwrap_or_default();
                match groups.iter_mut().find(|g| g.0 == group) {
                    Some(g) => g.1.push((b.to_string(), name)),
                    None => groups.push((group, vec![(b.to_string(), name)])),
                }
            }
        }
    }
    // The page's user fields, by number: a title block serves projects that name them differently.
    let user = UserFieldNo::ALL.iter().map(|n| Binding::Page(PageField::User(*n)));
    let user = user.map(|b| (b.text(), crate::text::label(&bind::name(&b)).to_string()));
    if let Some(page) = groups.iter_mut().find(|g| g.0 == tr!("cables.detail.page")) {
        page.1.extend(user);
    }
    groups
}

/// Draw the panel; returns what the window must do.
pub fn show(ui: &mut egui::Ui, ed: &mut Editor, writable: bool) -> Vec<Act> {
    let s = ecad_widgets::SHELL;
    let mut acts = Vec::new();
    let pages = ed.open_row().map_or(0, |r| r.pages);
    let layer = ed.open_row().map(|r| r.layer);
    let unit = ed.unit;
    let sample = ed.sample_data.clone();
    let sample_on = ed.sample;
    let edit_text = ed.canvas.edit_text.take();
    if let Some(track) = ed.canvas.track.filter(|_| ed.draft.is_some()) {
        super::tracks::show(ui, ed, track, &mut acts);
        return acts;
    }
    let Some(d) = ed.draft.as_mut() else {
        ui.label(RichText::new(tr!("library.browser.title_blocks")).font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::TITLE)));
        grey(ui, tr!("title_blocks.inspector.pick_a_title_block_on_the"));
        return acts;
    };
    let read_only = d.builtin;
    if d.selected.is_empty() {
        let outside = draft::outside(&ed.lay.fitted(&d.now.layout).layout).len();
        block_panel(ui, d, &mut acts, writable, pages, layer, &ed.notice, &mut ed.ask_discard, unit, outside);
        return acts;
    }
    let sel: Vec<usize> = d.selected.iter().copied().collect();
    let first = sel.first().copied().unwrap_or(0);
    // Its looks as they are stored, and its box as it stands on the sheet.
    let fitted = ed.lay.fitted(&d.now.layout);
    let there = fitted.place_of(first).and_then(|i| fitted.layout.items.get(i));
    let Some(item) = d.block().items.get(first).map(|i| there.map_or_else(|| i.clone(), |t| draft::placed(i, t))) else { return acts };
    // The header: the item's name and a grey line.
    let (title, kind) = match &item {
        BlockItem::Field { bind: b, .. } => (bind::name(b), tr!("title_blocks.inspector.field")),
        BlockItem::Text { .. } => (tr!("commands.actions.text").to_string(), tr!("commands.actions.text")),
        BlockItem::Line { .. } => (tr!("commands.actions.line").to_string(), tr!("commands.actions.line")),
        BlockItem::Shape { shape, .. } => {
            let word = crate::title_blocks::canvas::shape_word(shape);
            (word.to_string(), word)
        }
        BlockItem::RevTable { .. } => (tr!("title_blocks.inspector.revision_table").to_string(), tr!("title_blocks.inspector.table")),
        BlockItem::Logo { name, .. } => {
            (if name.is_empty() { tr!("title_blocks.canvas.logo").to_string() } else { name.clone() }, tr!("title_blocks.canvas.logo"))
        }
    };
    let title = if sel.len() > 1 { tr!("title_blocks.inspector.count_items", count = sel.len().to_string()) } else { title };
    heading(ui, &title);
    grey(ui, &format!("{kind} · {}", d.now.name));
    if read_only {
        built_in_note(ui);
    }
    ui.add_enabled_ui(!read_only, |ui| {
        // Value (fields only).
        if let BlockItem::Field { bind: b, if_empty, .. } = &item {
            let shown = sample.as_ref().filter(|_| sample_on).map(|sm| (bind::shown(sm.value(b), if_empty), sm.page.clone()));
            section(ui, tr!("settings.sheets.value"), &bind::name(b), |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("settings.project.filled_from")).small().color(c32(s.text_2)));
                    let mut pick = None;
                    // The bindings, grouped by their source, then Project field… (a free key).
                    let mut binds: Vec<String> = Vec::new();
                    let mut labels: Vec<String> = Vec::new();
                    for (group, items) in sources() {
                        for (bt, name) in items {
                            binds.push(bt);
                            labels.push(format!("{group} ▸ {name}"));
                        }
                    }
                    labels.push(tr!("title_blocks.inspector.project_field").to_string());
                    let options: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let current = format!("{} ▸ {}", crate::text::capital(bind::chip(b)), bind::name(b));
                    let mut i = binds.iter().position(|x| *x == b.text()).unwrap_or(usize::MAX);
                    let r = ecad_widgets::control::Select::new(&mut i, &options, tr!("settings.project.filled_from"))
                        .author_id(SOURCE)
                        .placeholder(&current)
                        .show(ui);
                    if r.changed() {
                        // The entry after the palette's bindings asks for a project key of one's own.
                        pick = match binds.get(i) {
                            Some(bt) => Binding::parse(bt).ok().map(Some),
                            None if i == binds.len() => Some(None),
                            None => None,
                        };
                    }
                    if let Some(choice) = pick {
                        if let Some(nb) = choice {
                            d.step();
                            for i in &sel {
                                if let Some(BlockItem::Field { bind: x, .. }) = d.block_mut().items.get_mut(*i) {
                                    *x = nb.clone();
                                }
                            }
                            acts.push(Act::Resample);
                        } else {
                            ed.project_key = Some(String::new());
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("title_blocks.inspector.shows")).small().color(c32(s.text_2)));
                    match &shown {
                        Some((v, page)) => {
                            ui.label(RichText::new(if v.is_empty() { "(empty)" } else { v }).color(c32(s.text_2)));
                            grey(ui, page);
                        }
                        None => grey(ui, "—"),
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("title_blocks.inspector.if_empty")).small().color(c32(s.text_2)));
                    let mut i = match if_empty {
                        IfEmpty::Blank => 0,
                        IfEmpty::Dash => 1,
                        IfEmpty::Missing => 2,
                        IfEmpty::Text(_) => 3,
                    };
                    let r = ecad_widgets::prim::segmented(
                        ui,
                        &mut i,
                        &[tr!("title_blocks.inspector.blank"), tr!("title_blocks.inspector.dash"), "?", tr!("title_blocks.inspector.text")],
                    );
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("title_blocks.inspector.if_empty")));
                    ecad_widgets::prim::author_id(&r, IFEMPTY);
                    let now = match i {
                        0 => IfEmpty::Blank,
                        1 => IfEmpty::Dash,
                        2 => IfEmpty::Missing,
                        _ => match if_empty {
                            IfEmpty::Text(t) => IfEmpty::Text(t.clone()),
                            _ => IfEmpty::Text(String::new()),
                        },
                    };
                    if now != *if_empty {
                        set_fields(d, &sel, |it| {
                            if let BlockItem::Field { if_empty: x, .. } = it {
                                *x = now.clone();
                            }
                        });
                    }
                });
                if let IfEmpty::Text(t) = if_empty {
                    let mut text = t.clone();
                    let r = ecad_widgets::control::TextEntry::new(&mut text, tr!("title_blocks.inspector.if_empty"))
                        .author_id(IFEMPTY_TEXT)
                        .placeholder("n/a")
                        .show(ui);
                    limit(&mut text, ecad_model::objects::title_block::MAX_IF_EMPTY_TEXT);
                    if r.changed() {
                        set_fields(d, &sel, |it| {
                            if let BlockItem::Field { if_empty: x, .. } = it {
                                *x = IfEmpty::Text(text.clone());
                            }
                        });
                    }
                }
            });
        }
        // Style (fields and texts).
        let draw = match &item {
            BlockItem::Field { draw, .. } | BlockItem::Text { draw, .. } => Some((own_height(*draw, sample.as_ref()), draw.style)),
            _ => None,
        };
        if let Some((draw, style)) = draw {
            section(
                ui,
                tr!("settings.sheets.style"),
                &tr!(
                    "title_blocks.inspector.size_mm_bold",
                    size = draw.size.to_string(),
                    bold = (if draw.bold { tr!("title_blocks.inspector.bold") } else { "" }).to_string()
                ),
                |ui| {
                    if let BlockItem::Text { text, .. } = &item {
                        ui.label(RichText::new(tr!("commands.actions.text")).small().color(c32(s.text_2)));
                        let mut t = text.clone();
                        let r = ecad_widgets::control::TextEntry::new(&mut t, tr!("commands.actions.text")).author_id(TEXT).show(ui);
                        limit(&mut t, ecad_model::objects::title_block::MAX_BODY_TEXT);
                        if edit_text == Some(first) {
                            r.request_focus();
                        }
                        if r.changed()
                            && let Some(BlockItem::Text { text: x, .. }) = d.block_mut().items.get_mut(first)
                        {
                            *x = t;
                        }
                        let mf = ui.small_button(tr!("title_blocks.inspector.make_field"));
                        with_id(mf.clone(), MAKE_FIELD);
                        if mf.clicked() {
                            make_field(d, first);
                            acts.push(Act::Resample);
                        }
                    }
                    if let BlockItem::Field { label, own_caption, bind: b, .. } = &item {
                        let own = frames::caption(b, sample.as_ref().map(|s| s.language).unwrap_or_default());
                        let now = match label {
                            _ if *own_caption => Caption::Own,
                            Some(_) => Caption::Typed,
                            None => Caption::None,
                        };
                        let all = [Caption::Own, Caption::Typed, Caption::None];
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr!("releases.compare.caption")).small().color(c32(s.text_2)));
                            let mut i = all.iter().position(|c| *c == now).unwrap_or(usize::MAX);
                            let r = ecad_widgets::prim::segmented(
                                ui,
                                &mut i,
                                &[tr!("title_blocks.inspector.its_own"), tr!("printed.typed"), tr!("cables.editor.none")],
                            );
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("releases.compare.caption")));
                            ecad_widgets::prim::author_id(&r, LABEL);
                            let Some(to) = all.get(i).filter(|c| **c != now) else { return };
                            // Each of them has its own, and types over what it has now.
                            let language = sample.as_ref().map(|s| s.language).unwrap_or_default();
                            set_fields(d, &sel, |it| {
                                let BlockItem::Field { label, own_caption, bind, .. } = it else { return };
                                let typed = || if *own_caption { Some(frames::caption(bind, language)) } else { label.clone() };
                                (*label, *own_caption) = match to {
                                    Caption::Own => (None, true),
                                    Caption::Typed => (typed().or_else(|| Some(frames::caption(bind, language))), false),
                                    Caption::None => (None, false),
                                };
                            });
                        });
                        match now {
                            Caption::Own => grey(ui, &tr!("title_blocks.inspector.in_the_drawing_language", caption = own)),
                            Caption::Typed => {
                                let mut text = label.clone().unwrap_or_default();
                                let t =
                                    ecad_widgets::control::TextEntry::new(&mut text, tr!("releases.compare.caption")).author_id(LABEL_TEXT).show(ui);
                                limit(&mut text, ecad_model::objects::title_block::MAX_BODY_TEXT);
                                if t.changed() {
                                    set_fields(d, &sel, |it| {
                                        if let BlockItem::Field { label: x, own_caption: false, .. } = it {
                                            *x = Some(text.clone());
                                        }
                                    });
                                }
                            }
                            Caption::None => {}
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("cables.list.size")).small().color(c32(s.text_2)));
                        let was = usize::from(style.is_none());
                        let mut i = was;
                        let r = ecad_widgets::prim::segmented(ui, &mut i, &[tr!("text_styles.text_style"), tr!("settings.text_styles.height")]);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("cables.list.size")));
                        ecad_widgets::prim::author_id(&r, SIZE_FROM);
                        if i == was {
                            return;
                        }
                        // The style that is nearest to how it is now; or how its style is now.
                        let near = |x: &TextDraw, of: BlockText| {
                            let t = ed.lay.sizes.as_ref().map(|s| *s.text.of_block(of));
                            t.map_or(f64::INFINITY, |t| (t.mm - x.size).abs() + if t.bold() == x.bold { 0.0 } else { 0.1 })
                        };
                        set_draw(d, &sel, |x| {
                            *x = own_height(*x, sample.as_ref());
                            if i == 0 {
                                x.style = BlockText::ALL.iter().copied().min_by(|a, b| near(x, *a).total_cmp(&near(x, *b)));
                            }
                        });
                    });
                    if let Some(now) = style {
                        let all = BlockText::ALL;
                        let named = |of: &BlockText| {
                            let name = style_name(*of);
                            let Some(t) = ed.lay.sizes.as_ref().map(|s| *s.text.of_block(*of)) else { return name.to_string() };
                            let bold = if t.bold() {
                                format!(", {}", tr!("title_blocks.inspector.bold").trim_start_matches([',', ' ']))
                            } else {
                                String::new()
                            };
                            format!("{name} · {}{bold}", millimetres_text(t.mm, unit))
                        };
                        let names: Vec<String> = all.iter().map(named).collect();
                        let words: Vec<&str> = names.iter().map(String::as_str).collect();
                        let mut i = all.iter().position(|x| *x == now).unwrap_or(usize::MAX);
                        let r = ecad_widgets::control::Select::new(&mut i, &words, tr!("text_styles.text_style")).author_id(STYLE).show(ui);
                        if r.changed()
                            && let Some(to) = all.get(i)
                        {
                            set_draw(d, &sel, |x| x.style = Some(*to));
                        }
                    } else {
                        let labels: Vec<String> = ed.text_sizes.iter().map(|v| crate::shell::spacing::words(v * unit_scale(unit), unit)).collect();
                        let references: Vec<&str> = labels.iter().map(String::as_str).collect();
                        let mut i = ed.text_sizes.iter().position(|v| (v - draw.size).abs() < 1e-9).unwrap_or(usize::MAX);
                        let r = ecad_widgets::prim::segmented(ui, &mut i, &references);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("settings.text_styles.height")));
                        ecad_widgets::prim::author_id(&r, SIZE);
                        let offered = ed.text_sizes.get(i).copied().filter(|v| (*v - draw.size).abs() > 1e-9);
                        ui.horizontal(|ui| {
                            let (mut mm, mut b) = (draw.size, draw.bold);
                            let range = MIN_TEXT_MM..=MAX_TEXT_MM;
                            let typed = ecad_widgets::control::number_drag(ui, length(&mut mm, unit, range).speed(0.1).update_while_editing(false));
                            typed.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("settings.text_styles.height")));
                            ecad_widgets::prim::author_id(&typed, HEIGHT);
                            let r = ecad_widgets::prim::Checkbox::new(&mut b, tr!("settings.text_styles.bold")).show(ui);
                            ecad_widgets::prim::author_id(&r, BOLD);
                            if let Some(v) = offered.or(typed.changed().then(|| (mm * 100.0).round() / 100.0)) {
                                set_draw(d, &sel, |l| *l = TextDraw { size: v, ..own_height(*l, sample.as_ref()) });
                            }
                            if r.changed() {
                                set_draw(d, &sel, |l| *l = TextDraw { bold: b, ..own_height(*l, sample.as_ref()) });
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("title_blocks.inspector.lines_at_most")).small().color(c32(s.text_2)));
                        let mut i = usize::from(draw.lines.saturating_sub(1));
                        let r = ecad_widgets::prim::segmented(ui, &mut i, &["1", "2", "3", "4"]);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("title_blocks.inspector.lines_at_most")));
                        ecad_widgets::prim::author_id(&r, LINES);
                        let lines = (i as u8).saturating_add(1).min(MAX_TEXT_LINES);
                        if lines != draw.lines {
                            set_draw(d, &sel, |l| l.lines = lines);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("title_blocks.inspector.align")).small().color(c32(s.text_2)));
                        let mut i = match draw.align {
                            Align::Left => 0,
                            Align::Centre => 1,
                            Align::Right => 2,
                        };
                        let r = ecad_widgets::prim::segmented(
                            ui,
                            &mut i,
                            &[tr!("title_blocks.inspector.left"), tr!("title_blocks.inspector.centre"), tr!("inspector.layout_tab.right")],
                        );
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("title_blocks.inspector.align")));
                        ecad_widgets::prim::author_id(&r, ALIGN);
                        let a = [Align::Left, Align::Centre, Align::Right].get(i).copied().unwrap_or_default();
                        if a != draw.align {
                            set_draw(d, &sel, |l| l.align = a);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("cables.list.colour")).small().color(c32(s.text_2)));
                        let mut i = usize::from(draw.colour == Ink::Red);
                        let r = ecad_widgets::prim::segmented(ui, &mut i, &[tr!("title_blocks.inspector.ink"), tr!("title_blocks.inspector.red")]);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("cables.list.colour")));
                        ecad_widgets::prim::author_id(&r, COLOUR);
                        let c = if i == 1 { Ink::Red } else { Ink::Ink };
                        if c != draw.colour {
                            set_draw(d, &sel, |l| l.colour = c);
                        }
                    });
                },
            );
        }
        // Box (every item).
        section(ui, tr!("inspector.box"), unit.sign(), |ui| match &item {
            BlockItem::Line { a, b, weight } => {
                let mut v = [a.0, a.1, b.0, b.1];
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("cables.list.from")).small().color(c32(s.text_2)));
                    num(ui, unit, &mut v[0], tr!("title_blocks.inspector.from_x"), BOX[0]);
                    num(ui, unit, &mut v[1], tr!("title_blocks.inspector.from_y"), BOX[1]);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("cables.list.to")).small().color(c32(s.text_2)));
                    num(ui, unit, &mut v[2], tr!("title_blocks.inspector.to_x"), BOX[2]);
                    num(ui, unit, &mut v[3], tr!("title_blocks.inspector.to_y"), BOX[3]);
                });
                let nw = weight_row(ui, *weight);
                let now = BlockItem::Line { a: (v[0], v[1]), b: (v[2], v[3]), weight: nw };
                if now != item {
                    d.step();
                    d.put(first, now, &fitted);
                }
            }
            other => {
                let Some(r) = other.bounds() else { return };
                let mut v = [r.x, r.y, r.w, r.h];
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("inspector.layout_tab.position")).small().color(c32(s.text_2)));
                    num(ui, unit, &mut v[0], tr!("title_blocks.inspector.x"), BOX[0]);
                    num(ui, unit, &mut v[1], tr!("title_blocks.inspector.y"), BOX[1]);
                });
                if let BlockItem::Shape { shape, weight } = other {
                    // Its size is what is drawn: the grips change it.
                    let now = weight_row(ui, *weight);
                    if now != *weight {
                        d.step();
                        d.put(first, BlockItem::Shape { shape: shape.clone(), weight: now }, &fitted);
                    }
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("cables.list.size")).small().color(c32(s.text_2)));
                        num(ui, unit, &mut v[2], tr!("settings.sheets.width"), BOX[2]);
                        num(ui, unit, &mut v[3], tr!("settings.text_styles.height"), BOX[3]);
                    });
                }
                let (bw, bh) = fitted.layout.size;
                let nr = ecad_model::objects::title_block::Rect::new(
                    v[0],
                    v[1],
                    if v[2] == r.w { r.w } else { v[2].max(0.5) },
                    if v[3] == r.h { r.h } else { v[3].max(0.5) },
                );
                if nr != r {
                    if nr.x < 0.0 || nr.y < 0.0 || nr.right() > bw + 1e-9 || nr.top() > bh + 1e-9 {
                        ui.label(
                            RichText::new(tr!(
                                "title_blocks.inspector.keep_inside",
                                width = millimetres_text(bw, unit),
                                height = millimetres_text(bh, unit)
                            ))
                            .small()
                            .color(c32(s.warning)),
                        );
                    } else {
                        d.step();
                        let (dx, dy) = (nr.x - r.x, nr.y - r.y);
                        for i in &sel {
                            let Some(there) = fitted.place_of(*i).and_then(|i| fitted.layout.items.get(i)) else { continue };
                            let Some(mut x) = d.block().items.get(*i).map(|i| draft::placed(i, there)) else { continue };
                            if *i == first && !matches!(x, BlockItem::Shape { .. }) {
                                set_rect(&mut x, nr);
                            } else {
                                x = draft::moved(&x, dx, dy);
                            }
                            d.put(*i, x, &fitted);
                        }
                    }
                }
                if let BlockItem::RevTable { rows, header, newest, .. } = other {
                    let own = rows.count(sample.as_ref().map_or(1, |s| s.revision_rows));
                    let (was, mut from_settings) = (*rows == RevRows::Settings, *rows == RevRows::Settings);
                    let (mut rws, mut hd, mut nw) = (own, *header, usize::from(*newest == Newest::Bottom));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("inspector.layout_tab.rows")).small().color(c32(s.text_2)));
                        let set = ecad_widgets::prim::Checkbox::new(&mut from_settings, tr!("title_blocks.tracks.from_settings")).show(ui);
                        ecad_widgets::prim::author_id(&set, ROWS_FROM);
                        let typed = egui::DragValue::new(&mut rws).range(1..=ecad_model::objects::title_block::MAX_TABLE_ROWS);
                        let r = ui.add_enabled_ui(!was, |ui| ecad_widgets::control::number_drag(ui, typed)).inner;
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("inspector.layout_tab.rows")));
                        ecad_widgets::prim::author_id(&r, ROWS);
                    });
                    ui.horizontal(|ui| {
                        let h = ecad_widgets::prim::Checkbox::new(&mut hd, tr!("title_blocks.inspector.header")).show(ui);
                        ecad_widgets::prim::author_id(&h, HEADER);
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("title_blocks.inspector.newest")).small().color(c32(s.text_2)));
                        let r =
                            ecad_widgets::prim::segmented(ui, &mut nw, &[tr!("title_blocks.inspector.top"), tr!("title_blocks.inspector.bottom")]);
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("title_blocks.inspector.newest")));
                        ecad_widgets::prim::author_id(&r, NEWEST);
                    });
                    let cols = sample
                        .as_ref()
                        .map(|s| s.input.rev_columns.iter().map(|c| c.header.clone()).collect::<Vec<_>>().join(", "))
                        .unwrap_or_default();
                    grey(ui, &tr!("title_blocks.inspector.columns_from_settings_revisions_cols", cols = cols.to_string()));
                    let n = if nw == 1 { Newest::Bottom } else { Newest::Top };
                    if (rws, hd, n, from_settings) != (own, *header, *newest, was) {
                        d.step();
                        if let Some(BlockItem::RevTable { rows, header, newest, .. }) = d.block_mut().items.get_mut(first) {
                            (*header, *newest) = (hd, n);
                            if from_settings != was || rws != own {
                                *rows = if from_settings { RevRows::Settings } else { RevRows::Count(rws) };
                            }
                        }
                    }
                }
                if let BlockItem::Logo { prims, image, .. } = other {
                    let rp = ui.small_button(tr!("title_blocks.inspector.replace"));
                    with_id(rp.clone(), "library.tb.inspector.logo.replace");
                    if rp.clicked() {
                        ed.dxf = Some(crate::title_blocks::DxfAsk { logo_at: Some(r), ..crate::title_blocks::DxfAsk::default() });
                    }
                    match (ed.logos.of(*image, prims), prims.len()) {
                        (Some((name, _)), _) if image.is_some() => grey(ui, name),
                        (_, 0) => grey(ui, tr!("title_blocks.inspector.shows_the_project_logo")),
                        (_, n) => grey(ui, &tr!("title_blocks.inspector.count_shapes", count = n.to_string())),
                    }
                }
            }
        });
    });
    acts
}

/// Keep `text` to at most `max` characters (the bounds the entries kept before the shared components).
fn limit(text: &mut String, max: usize) {
    if text.chars().count() > max {
        *text = text.chars().take(max).collect();
    }
}

/// A length box named `name` (words) with the stable id `id`, in the project's `unit`; what it changes is millimetres. Typed
/// millimetres go to tenths, so a value read off a drawing stands on the block's grid.
fn num(ui: &mut egui::Ui, unit: LengthUnit, v: &mut f64, name: &str, id: &str) {
    let r = ecad_widgets::control::number_drag(ui, length(v, unit, 0.0..=2400.0));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
    ecad_widgets::prim::author_id(&r, id);
    if r.changed() && unit == LengthUnit::Millimetre {
        *v = snap(*v, false);
    }
}

/// A drag value over `mm`, shown and typed in `unit` (another unit may be typed after the number).
pub(crate) fn length<N: egui::emath::Numeric>(mm: &mut N, unit: LengthUnit, range: std::ops::RangeInclusive<N>) -> egui::DragValue<'_> {
    egui::DragValue::new(mm)
        .speed(0.5)
        .range(range)
        .custom_formatter(move |v, _| millimetres_text(v, unit))
        .custom_parser(move |typed| typed_millimetres(typed, unit).0)
}

fn set_rect(item: &mut BlockItem, r: ecad_model::objects::title_block::Rect) {
    match item {
        BlockItem::Text { at, .. } | BlockItem::Field { at, .. } | BlockItem::RevTable { at, .. } | BlockItem::Logo { at, .. } => *at = r,
        BlockItem::Line { .. } | BlockItem::Shape { .. } => {}
    }
}

/// Apply `f` to every selected field (one undo step).
fn set_fields(d: &mut Draft, sel: &[usize], f: impl Fn(&mut BlockItem)) {
    d.step();
    for i in sel {
        if let Some(x) = d.block_mut().items.get_mut(*i) {
            f(x);
        }
    }
}

/// Apply `f` to the style of every selected field and text (one undo step).
fn set_draw(d: &mut Draft, sel: &[usize], f: impl Fn(&mut TextDraw)) {
    set_fields(d, sel, |it| {
        if let BlockItem::Field { draw, .. } | BlockItem::Text { draw, .. } = it {
            f(draw);
        }
    });
}

/// Make field: a text becomes a field that keeps its box and style; its text
/// becomes the label and the binding a project field named after it.
pub(crate) fn make_field(d: &mut Draft, i: usize) {
    let Some(BlockItem::Text { at, text, draw }) = d.block().items.get(i).cloned() else { return };
    d.step();
    let key: String = text
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .chars()
        .take(bind::MAX_KEY_CHARS)
        .collect();
    let key = if key.is_empty() { "field".to_string() } else { key };
    let Some(key) = ecad_model::objects::title_block::ProjectKey::new(&key) else { return };
    if let Some(x) = d.block_mut().items.get_mut(i) {
        *x = BlockItem::Field { at, bind: Binding::Project(key), label: Some(text), own_caption: false, draw, if_empty: IfEmpty::Blank };
    }
}

/// The block's panel, with nothing selected.
#[allow(clippy::too_many_arguments)]
fn block_panel(
    ui: &mut egui::Ui, d: &mut Draft, acts: &mut Vec<Act>, writable: bool, pages: usize, layer: Option<ecad_model::registry::styles::Layer>,
    notice: &Option<String>, ask_discard: &mut bool, unit: LengthUnit, outside: usize,
) {
    let s = ecad_widgets::SHELL;
    heading(ui, &d.now.name);
    let line = if outside > 0 {
        tr!("title_blocks.inspector.n_item_is_outside_the_block", n = outside as u64)
    } else {
        tr!("title_blocks.inspector.title_block_count_items", count = d.block().items.len().to_string())
    };
    ui.label(RichText::new(line).small().color(if outside > 0 { c32(s.warning) } else { c32(s.text_3) }));
    if d.builtin {
        built_in_note(ui);
        return;
    }
    // Save first: the consequence line, then the buttons.
    let changed = d.changed();
    let consequence = match pages {
        0 => tr!("title_blocks.inspector.saving_changes_no_pages_yet").to_string(),
        1 => tr!("title_blocks.inspector.saving_changes_1_page").to_string(),
        n => tr!("title_blocks.inspector.saving_changes_n_pages", n = n.to_string()),
    };
    if changed {
        let r = ui.label(RichText::new(&consequence).color(c32(s.text)));
        ecad_widgets::prim::author_id(&r, CONSEQUENCE);
    }
    ui.horizontal(|ui| {
        let save = ui.add(crate::title_blocks::list::gate(
            ecad_widgets::prim::Button::new(tr!("reports.panel.save")).kind(ecad_widgets::prim::Kind::Primary).small(),
            writable && changed,
        ));
        ecad_widgets::prim::author_id(&save, SAVE);
        if save.clicked() && writable && changed {
            acts.push(Act::Save);
        }
        let discard = ui.add_enabled(changed, egui::Button::new(tr!("library.browser.discard")).small());
        ecad_widgets::prim::author_id(&discard, DISCARD);
        if discard.clicked() {
            *ask_discard = true;
        }
    });
    if !writable {
        ui.label(RichText::new(crate::text::label(crate::title_blocks::WRITES_OFF)).small().color(c32(s.text_3)));
    }
    if *ask_discard {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("title_blocks.inspector.discard_the_changes_to_name", name = d.now.name.to_string())).small());
            if ui.small_button(tr!("library.browser.discard")).clicked() {
                acts.push(Act::Discard);
            }
            if ui.small_button(tr!("library.details.keep")).clicked() {
                *ask_discard = false;
            }
        });
    }
    if let Some(n) = notice {
        ui.label(RichText::new(n).small().color(c32(s.warning)));
    }
    ui.add_space(space::M);
    ui.label(RichText::new(tr!("history.panel.name")).small().color(c32(s.text_2)));
    let mut name = d.now.name.clone();
    let r = ecad_widgets::control::TextEntry::new(&mut name, tr!("history.panel.name")).author_id(NAME).show(ui);
    limit(&mut name, ecad_model::objects::styles::MAX_NAME_CHARS);
    if r.changed() && ecad_model::objects::styles::is_name(&name) {
        d.now.name = name;
    }
    let sheet = d.now.fields.get("sheet").cloned().unwrap_or_default();
    grey(
        ui,
        &tr!(
            "title_blocks.inspector.sheet_sheet_from_frame",
            sheet = (if sheet == "page" { tr!("title_blocks.inspector.of_each_page").to_string() } else { sheet }).to_string()
        ),
    );
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr!("cables.list.size")).small().color(c32(s.text_2)));
        let (mut w, mut h) = d.block().size;
        let a = ecad_widgets::control::number_drag(ui, length(&mut w, unit, 1.0..=2400.0));
        ui.label("×");
        let b = ecad_widgets::control::number_drag(ui, length(&mut h, unit, 1.0..=400.0));
        a.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("cables.list.size")));
        ecad_widgets::prim::author_id(&a, BLOCK_SIZE);
        if (a.changed() || b.changed()) && (w, h) != d.block().size {
            d.step();
            d.block_mut().size = if unit == LengthUnit::Millimetre { (snap(w, false), snap(h, false)) } else { (w, h) };
        }
    });
    let in_project = !matches!(layer, Some(ecad_model::registry::styles::Layer::Standard));
    let layer_word = if in_project { tr!("inspector.checks_tab.project") } else { tr!("library.browser.standard") };
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr!("library.browser.source")).small().color(c32(s.text_2)));
        let r = ui.label(layer_word);
        ecad_widgets::prim::author_id(&r, LAYER);
        if in_project {
            let p = ui.add_enabled(writable, egui::Button::new(tr!("settings.style_catalogues.promote_to_standard")).small());
            if p.clicked() {
                acts.push(Act::Run(TbWrite::Promote(d.id.clone())));
            }
        }
    });
    grey(ui, &tr!("title_blocks.inspector.used_by_pages", pages = tr!("library.review.n_page", n = pages as u64)));
}

/// The row that sets a line thin or thick; what it is after.
fn weight_row(ui: &mut egui::Ui, now: LineWeight) -> LineWeight {
    let mut i = usize::from(now == LineWeight::Thick);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr!("title_blocks.inspector.weight")).small().color(c32(ecad_widgets::SHELL.text_2)));
        let r = ecad_widgets::prim::segmented(ui, &mut i, &[tr!("title_blocks.inspector.thin"), tr!("title_blocks.inspector.thick")]);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("title_blocks.inspector.weight")));
        ecad_widgets::prim::author_id(&r, WEIGHT);
    });
    if i == 1 { LineWeight::Thick } else { LineWeight::Thin }
}
