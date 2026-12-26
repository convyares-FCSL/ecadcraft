//! Shapes drawn on the page, in the Device card: their fill, and which lie on top ([`show`]).
//!
//! Each change is one `modifyshapes` for all the shapes picked.
//!
//! **Update map:** the picked shapes are read from the project every frame they are shown.

use ecad_electrical::pages::commands::shapes::{FillColour, FillKind, Modifyshapes, ModifyshapesParams, Order, shape_of, takes_fill};
use ecad_engine::project::Mapped;
use ecad_model::{Color, ItemId, ShapeFill, Word};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::inspector::widgets as w;
use crate::shell::app::App;

/// Stable ids (author ids) of the picked shapes' rows.
pub const FILL: &str = "ecad.shape.fill";
pub const COLOUR: &str = "ecad.shape.colour";
pub const SPACING: &str = "ecad.shape.spacing";
pub const FRONT: &str = "ecad.shape.front";
pub const BACK: &str = "ecad.shape.back";
/// A refusal, under the rows.
pub const ERROR: &str = "ecad.shape.error";

/// The shapes picked on the page shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub shapes: Vec<ItemId>,
    /// The fill of those that can have one, when it is the same; `None` when none can.
    fill: Option<Fill>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fill {
    Same(Option<ShapeFill>),
    Differ,
}

/// The spacing being typed, and the last refusal.
#[derive(Debug, Default)]
pub struct ShapeTab {
    of: Option<Picked>,
    spacing: String,
    error: Option<String>,
}

/// The shapes picked, when nothing else is.
pub fn picked(t: &mut App) -> Option<Picked> {
    let picked = t.cad.session.selection().as_slice().to_vec();
    if picked.is_empty() {
        return None;
    }
    let uid = t.cad.session.state().ok()?.uid;
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let map = &p.pages.get(&p.page_of(uid)?)?.map;
        let doc = p.ledger.document();
        let (mut shapes, mut fill) = (Vec::new(), None);
        for h in picked {
            let Some(Mapped::Item(id)) = map.get(h) else { return None };
            // A shape of a device is its device's: the card is about that.
            let item = shape_of(doc, id).filter(|_| doc.representation_of_item(id).is_none())?;
            shapes.push(id);
            if takes_fill(item) {
                fill = Some(match fill {
                    None => Fill::Same(item.fill),
                    Some(Fill::Same(was)) if was == item.fill => Fill::Same(was),
                    Some(_) => Fill::Differ,
                });
            }
        }
        Some(Picked { shapes, fill })
    })
    .ok()
    .flatten()
}

fn colour_word(c: FillColour) -> &'static str {
    match c {
        FillColour::Black => tr!("printed.colour.black"),
        FillColour::LightGrey => tr!("inspector.shapes.light_grey"),
        FillColour::Grey => tr!("printed.colour.grey"),
        FillColour::Yellow => tr!("printed.colour.yellow"),
        FillColour::Orange => tr!("printed.colour.orange"),
        FillColour::Red => tr!("printed.colour.red"),
        FillColour::Green => tr!("printed.colour.green"),
        FillColour::Blue => tr!("printed.colour.blue"),
        FillColour::Brown => tr!("printed.colour.brown"),
        FillColour::White => tr!("printed.colour.white"),
    }
}

/// The picked shapes' rows.
pub fn show(t: &mut App, ui: &mut egui::Ui, v: &Picked, writable: bool) {
    let same = match v.fill {
        Some(Fill::Same(f)) => f,
        _ => None,
    };
    let spacing = same.and_then(|f| f.pattern.spacing()).map(crate::inspector::images::mm).unwrap_or_default();
    let tab = &mut t.settings.shape_tab;
    if tab.of.as_ref() != Some(v) {
        let error = tab.error.take().filter(|_| tab.of.as_ref().is_some_and(|was| was.shapes == v.shapes));
        *tab = ShapeTab { of: Some(v.clone()), spacing: spacing.clone(), error };
    }
    let same_shapes = || ModifyshapesParams { shapes: v.shapes.clone(), ..Default::default() };
    let mut change = None;
    ui.add_space(space::M);
    if let Some(fill) = v.fill {
        const KINDS: [FillKind; 4] = [FillKind::None, FillKind::Solid, FillKind::Lines, FillKind::Dots];
        let words = [tr!("cables.editor.none"), tr!("inspector.shapes.solid"), tr!("shell.toggles.lines"), tr!("shell.toggles.dots")];
        let now = if fill == Fill::Differ { None } else { KINDS.iter().position(|k| *k == FillKind::of(same)) };
        let to = w::row(ui, tr!("inspector.panel_page.fill"), |ui| w::segmented(ui, &words, now, writable, FILL, ""));
        if let Some(kind) = to.and_then(|i| KINDS.get(i).copied()) {
            change = Some(ModifyshapesParams { fill: Some(kind), ..same_shapes() });
        }
    }
    if let Some(f) = same {
        let words: Vec<&str> = FillColour::ALL.iter().map(|c| colour_word(*c)).collect();
        let mut k = FillColour::ALL.iter().position(|c| c.color() == f.color).unwrap_or(usize::MAX);
        let shown = match f.color {
            Color::Rgb(rgb) => ecad_model::palette::Color::hex(rgb),
            _ => ecad_model::palette::Color::hex(0),
        };
        let other = shown.to_hex();
        let r = w::row(ui, tr!("cables.list.colour"), |ui| {
            let list = Select::new(&mut k, &words, tr!("cables.list.colour")).author_id(COLOUR).placeholder(&other).swatch(Some((shown, None)));
            list.read_only(!writable).width(ui.available_width()).show(ui)
        });
        if r.changed()
            && let Some(c) = FillColour::ALL.get(k)
        {
            change = Some(ModifyshapesParams { colour: Some(c.word().to_string()), ..same_shapes() });
        }
        if f.pattern.spacing().is_some() {
            let label = tr!("shell.toggles.spacing");
            let buf = &mut tab.spacing;
            let r = w::row(ui, label, |ui| {
                TextEntry::new(buf, label).author_id(SPACING).hint("mm").width(ui.available_width()).read_only(!writable).show(ui)
            });
            if r.lost_focus() && buf.trim() != spacing {
                match buf.trim().trim_end_matches("mm").trim().replace(',', ".").parse::<f64>() {
                    Ok(n) => change = Some(ModifyshapesParams { spacing: Some(n), ..same_shapes() }),
                    Err(_) => {
                        tab.error = Some(tr!("inspector.images.not_a_length", typed = buf.trim().to_string()).to_string());
                        buf.clone_from(&spacing);
                    }
                }
            }
        }
    }
    ui.add_space(space::S);
    ui.horizontal(|ui| {
        for (label, id, to) in [(tr!("inspector.shapes.to_front"), FRONT, Order::Front), (tr!("inspector.shapes.to_back"), BACK, Order::Back)] {
            let r = ui.add_enabled_ui(writable, |ui| w::button(ui, label, false, None)).inner;
            ecad_widgets::prim::author_id(&r, id);
            if r.clicked() {
                change = Some(ModifyshapesParams { order: Some(to), ..same_shapes() });
            }
        }
    });
    if let Some(e) = &tab.error {
        ui.add_space(space::S);
        let l = ui.add(egui::Label::new(w::rich(ui, e, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error))).wrap());
        ecad_widgets::prim::author_id(&l, ERROR);
    }
    if let Some(p) = change {
        let done = t.call::<Modifyshapes>(p);
        let tab = &mut t.settings.shape_tab;
        *tab = ShapeTab { of: None, error: done.err().map(|e| e.to_string()), ..ShapeTab::default() };
    }
}
