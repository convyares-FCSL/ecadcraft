//! A note or a text drawn on the page, in the Device card: its words, height, width and alignment ([`show`]).
//!
//! Each change is one `modifytext`. The words can also be typed on the page: a double click on the text.
//!
//! **Update map:** the picked text is read from the project every frame it is shown.

use ecad_electrical::pages::commands::texts::{Modifytext, ModifytextParams};
use ecad_engine::project::Mapped;
use ecad_model::{ItemId, ItemKind, Primitive, TextHAlign};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextArea, TextEntry};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::inspector::widgets as w;
use crate::shell::app::App;

/// Stable ids (author ids) of the picked text's rows.
pub const WORDS: &str = "ecad.text.words";
pub const HEIGHT: &str = "ecad.text.height";
pub const WIDTH: &str = "ecad.text.width";
pub const ALIGN: &str = "ecad.text.align";
/// A refusal, under the rows.
pub const ERROR: &str = "ecad.text.error";

/// The text picked on the page shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked {
    pub text: ItemId,
    pub says: String,
    height: f64,
    width: Option<f64>,
    align: TextHAlign,
}

/// What is being typed, and the last refusal.
#[derive(Debug, Default)]
pub struct TextTab {
    of: Option<Picked>,
    words: String,
    height: String,
    width: String,
    error: Option<String>,
}

/// The text picked, when nothing else is.
pub fn picked(t: &mut App) -> Option<Picked> {
    let &[h] = t.cad.session.selection().as_slice() else { return None };
    let uid = t.cad.session.state().ok()?.uid;
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let map = &p.pages.get(&p.page_of(uid)?)?.map;
        let Some(Mapped::Item(text)) = map.get(h) else { return None };
        let doc = p.ledger.document();
        match &doc.items().get(&text)?.kind {
            ItemKind::Primitive(Primitive::Text { height, value, halign, width, .. }) if doc.representation_of_item(text).is_none() => {
                Some(Picked { text, says: value.clone(), height: *height, width: *width, align: *halign })
            }
            _ => None,
        }
    })
    .ok()
    .flatten()
}

/// The picked text's rows.
pub fn show(t: &mut App, ui: &mut egui::Ui, v: &Picked, writable: bool) {
    let mm = crate::inspector::images::mm;
    let shown = (mm(v.height), v.width.map(mm).unwrap_or_default());
    let tab = &mut t.settings.text_tab;
    if tab.of.as_ref() != Some(v) {
        let error = tab.error.take().filter(|_| tab.of.as_ref().is_some_and(|was| was.text == v.text));
        *tab = TextTab { of: Some(v.clone()), words: v.says.clone(), height: shown.0.clone(), width: shown.1.clone(), error };
    }
    let same = || ModifytextParams { text: v.text, says: None, at: None, height: None, width: None, align: None };
    let mut change = None;
    ui.add_space(space::M);
    let area = ui.add_enabled_ui(writable, |ui| TextArea::new(&mut tab.words, tr!("commands.actions.text")).author_id(WORDS).rows(5).show(ui)).inner;
    if area.lost_focus() && tab.words != v.says {
        change = Some(ModifytextParams { says: Some(tab.words.clone()), ..same() });
    }
    ui.add_space(space::S);
    let number = |typed: &str| typed.trim().trim_end_matches("mm").trim().replace(',', ".").parse::<f64>();
    let rows = [
        (tr!("settings.text_styles.height"), HEIGHT, "mm", &mut tab.height, &shown.0),
        (tr!("settings.sheets.width"), WIDTH, if tab.width.is_empty() { tr!("inspector.texts.no_wrapping") } else { "mm" }, &mut tab.width, &shown.1),
    ];
    for (label, id, hint, buf, was) in rows {
        let r = w::row(ui, label, |ui| TextEntry::new(buf, label).author_id(id).hint(hint).width(ui.available_width()).read_only(!writable).show(ui));
        if !r.lost_focus() || buf.trim() == was {
            continue;
        }
        let typed = if id == WIDTH && buf.trim().is_empty() { Ok(0.0) } else { number(buf) };
        match typed {
            Ok(n) if id == HEIGHT => change = Some(ModifytextParams { height: Some(n), ..same() }),
            Ok(n) => change = Some(ModifytextParams { width: Some(n), ..same() }),
            Err(_) => {
                tab.error = Some(tr!("inspector.images.not_a_length", typed = buf.trim().to_string()).to_string());
                buf.clone_from(was);
            }
        }
    }
    const ALIGNS: [TextHAlign; 3] = [TextHAlign::Left, TextHAlign::Center, TextHAlign::Right];
    let words = [tr!("title_blocks.inspector.left"), tr!("title_blocks.inspector.centre"), tr!("inspector.layout_tab.right")];
    let now = ALIGNS.iter().position(|a| *a == v.align);
    let to = w::row(ui, tr!("title_blocks.inspector.align"), |ui| w::segmented(ui, &words, now, writable, ALIGN, ""));
    if let Some(align) = to.and_then(|i| ALIGNS.get(i).copied()) {
        change = Some(ModifytextParams { align: Some(align), ..same() });
    }
    if let Some(e) = &tab.error {
        ui.add_space(space::S);
        let l = ui.add(egui::Label::new(w::rich(ui, e, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error))).wrap());
        ecad_widgets::prim::author_id(&l, ERROR);
    }
    if let Some(p) = change {
        let done = t.call::<Modifytext>(p);
        let tab = &mut t.settings.text_tab;
        *tab = TextTab { of: None, error: done.err().map(|e| e.to_string()), ..TextTab::default() };
    }
}
