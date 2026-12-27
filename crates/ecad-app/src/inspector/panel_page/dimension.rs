//! A dimension's section in the right panel: what each end holds on to and at which point, the direction it measures,
//! how far its line stands off, and the text printed on it.
//!
//! The text is the measured length unless words are typed over it; typed over, the section says so with what it
//! measures, and **Use the measured length** clears them. Each change is one `dimension {item, …}`, one transaction.

use ecad_model::Word;
use ecad_model::objects::panel::{Anchor, Axis, CutOutShape, ItemPoint, PanelItemKind};
use ecad_model::{Document, EnclosureId, PanelItem, PanelItemId, RepresentationId};
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::tokens::ui_type;
use eframe::egui;
use serde_json::{Value, json};

use super::{Do, Ed, millimetres};
use crate::inspector::widgets as w;

/// The section's id.
pub const DIMENSION: &str = "panel.dimension";
/// The stable id of the button that brings the measured length back.
pub const MEASURED: &str = "ecad.panel.dimension.measured";

/// What an end can hold on to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Face(ecad_model::objects::panel::Face),
    Item(PanelItemId),
    Footprint(RepresentationId),
}

impl Held {
    fn of(a: &Anchor) -> Self {
        match a {
            Anchor::Face { face, .. } => Held::Face(*face),
            Anchor::Item { item, .. } => Held::Item(*item),
            Anchor::Footprint { rep, .. } => Held::Footprint(*rep),
        }
    }

    fn at(self, point: ItemPoint) -> Anchor {
        match self {
            Held::Face(face) => Anchor::Face { face, point },
            Held::Item(item) => Anchor::Item { item, point },
            Held::Footprint(rep) => Anchor::Footprint { rep, point },
        }
    }
}

fn point_of(a: &Anchor) -> ItemPoint {
    match a {
        Anchor::Face { point, .. } | Anchor::Item { point, .. } | Anchor::Footprint { point, .. } => *point,
    }
}

/// What the section reads of the dimension beside its record.
#[derive(Debug, Clone, PartialEq)]
pub struct DimensionView {
    /// What an end can hold on to on the dimension's face, each with its name and whether it is a run, which has ends.
    things: Vec<(Held, String, bool)>,
    /// What it measures, in mm; `None` while an end is lost.
    pub length: Option<f64>,
}

impl DimensionView {
    /// What the section of dimension `it` on enclosure `e` reads; `names` are the names of its rails, runs and fitted plates.
    pub(super) fn of(doc: &Document, e: EnclosureId, it: &PanelItem, names: &[(PanelItemId, String)]) -> Self {
        use ecad_electrical::panel;
        let mut things = vec![(Held::Face(it.face), crate::panels::views::face_word(it.face).to_string(), false)];
        let on_face = |i: &PanelItem| i.enclosure == e && i.face == it.face;
        for (id, name) in names {
            if doc.panel_items().get(id).is_some_and(on_face) {
                let run = !doc.panel_items().get(id).is_some_and(PanelItem::is_fitted_plate);
                things.push((Held::Item(*id), name.clone(), run));
            }
        }
        for (id, i) in doc.panel_items().iter().filter(|(_, i)| on_face(i)) {
            if let PanelItemKind::CutOut { at, shape } = &i.kind {
                things.push((Held::Item(*id), cut_out_name(i, *at, shape), false));
            }
        }
        let mut devices: Vec<_> = panel::footprints(doc, e).into_iter().filter(|f| f.place.face == it.face).collect();
        devices.sort_by_cached_key(|f| ecad_electrical::devices::tags::tag_words(doc, f.device));
        things.extend(devices.iter().map(|f| (Held::Footprint(f.rep), ecad_electrical::devices::tags::tag_words(doc, f.device), false)));
        Self { things, length: panel::dimension_length(doc, it) }
    }
}

/// `Cut-out Ø22.5 at 120, 300`, or its note in place of `Cut-out Ø22.5`.
fn cut_out_name(it: &PanelItem, at: ecad_model::objects::panel::FacePt, shape: &CutOutShape) -> String {
    let what = it.note.as_ref().map_or_else(
        || {
            let size = match shape {
                CutOutShape::Rect { width, height } => format!("{} \u{d7} {}", millimetres(width.0), millimetres(height.0)),
                CutOutShape::Round { diameter } => format!("\u{d8}{}", millimetres(diameter.0)),
            };
            format!("{} {size}", tr!("commands.actions.cut_out"))
        },
        |n| n.as_str().to_string(),
    );
    tr!("inspector.dimension.thing_at", thing = what, x = millimetres(at.x.0), y = millimetres(at.y.0))
}

fn point_word(p: ItemPoint) -> &'static str {
    match p {
        ItemPoint::Start => tr!("inspector.dimension.start"),
        ItemPoint::End => tr!("inspector.dimension.end"),
        ItemPoint::Centre => tr!("title_blocks.inspector.centre"),
        ItemPoint::Left => tr!("inspector.dimension.left"),
        ItemPoint::Right => tr!("inspector.dimension.right"),
        ItemPoint::Bottom => tr!("inspector.dimension.bottom"),
        ItemPoint::Top => tr!("inspector.dimension.top"),
        ItemPoint::BottomLeft => tr!("panels.views.bottom_left"),
        ItemPoint::BottomRight => tr!("panels.views.bottom_right"),
        ItemPoint::TopLeft => tr!("panels.views.top_left"),
        ItemPoint::TopRight => tr!("panels.views.top_right"),
    }
}

/// One end's two rows: what it holds on to, then the point of it. The end picked, once one is.
fn end(ui: &mut egui::Ui, v: &DimensionView, a: &Anchor, label: &str, id: &str, writable: bool) -> Option<Anchor> {
    let held = Held::of(a);
    let words: Vec<&str> = v.things.iter().map(|t| t.1.as_str()).collect();
    let at = v.things.iter().position(|t| t.0 == held);
    // What it held on to may be gone: no choice shows as made, and the row says so.
    let mut k = at.unwrap_or(words.len());
    let thing = w::row(ui, label, |ui| {
        let gone = tr!("inspector.dimension.gone");
        Select::new(&mut k, &words, label).author_id(id).placeholder(gone).read_only(!writable).show(ui).changed()
    });
    let point = point_of(a);
    if thing {
        let (held, _, run) = v.things.get(k)?;
        // Only a run has ends; anything else is held at its centre in place of one.
        let kept = if !run && matches!(point, ItemPoint::Start | ItemPoint::End) { ItemPoint::Centre } else { point };
        return Some(held.at(kept));
    }
    let run = at.and_then(|i| v.things.get(i)).is_some_and(|t| t.2);
    let points: Vec<ItemPoint> =
        ItemPoint::ALL.iter().copied().filter(|p| run || *p == point || !matches!(p, ItemPoint::Start | ItemPoint::End)).collect();
    let words: Vec<&str> = points.iter().map(|p| point_word(*p)).collect();
    let mut k = points.iter().position(|p| *p == point).unwrap_or(0);
    let label = tr!("library.builder.point");
    let picked = w::row(ui, label, |ui| {
        Select::new(&mut k, &words, label).author_id(&format!("{id}.point")).read_only(!writable || at.is_none()).show(ui).changed()
    });
    points.get(k).filter(|_| picked).map(|p| held.at(*p))
}

/// The section's rows for dimension `it`.
pub(super) fn rows(ui: &mut egui::Ui, ed: &mut Ed<'_>, it: &PanelItem, v: &DimensionView, with: &dyn Fn(&str, Value) -> Value, todo: &mut Vec<Do>) {
    let PanelItemKind::Dimension { a, b, axis, offset } = &it.kind else { return };
    for (key, anchor, label) in [("a", a, tr!("inspector.dimension.from")), ("b", b, tr!("inspector.dimension.to"))] {
        if let Some(to) = end(ui, v, anchor, label, &format!("ecad.{DIMENSION}.{key}"), ed.writable) {
            todo.push(("dimension", with(key, json!(to))));
        }
    }
    let axes = [tr!("commands.actions.horizontal"), tr!("commands.actions.vertical")];
    let at = Axis::ALL.iter().position(|x| x == axis);
    if let Some(k) =
        w::row(ui, tr!("inspector.dimension.direction"), |ui| w::segmented(ui, &axes, at, ed.writable, &format!("ecad.{DIMENSION}.axis"), ""))
        && Some(k) != at
        && let Some(x) = Axis::ALL.get(k)
    {
        todo.push(("dimension", with("axis", json!(x.word()))));
    }
    let label = tr!("inspector.layout_tab.offset");
    if let Some(t) = w::row(ui, label, |ui| {
        ed.entry(ui, label, &format!("ecad.{DIMENSION}.offset"), &millimetres(offset.0), Some(tr!("inspector.panel_page.mm")), ui.available_width())
    }) && let Some(mm) = ed.mm(label, &t)
    {
        todo.push(("dimension", with("offset", json!(mm))));
    }
    let typed = it.note.as_ref().map(|n| n.as_str().to_string()).unwrap_or_default();
    let measured = v.length.map(ecad_electrical::panel::dimension_text).unwrap_or_default();
    let label = tr!("inspector.dimension.text");
    if let Some(t) =
        w::row(ui, label, |ui| ed.entry_or(ui, label, &format!("ecad.{DIMENSION}.text"), (&typed, &measured), None, ui.available_width()))
    {
        todo.push(("dimension", with("text", json!(t))));
    }
    if typed.is_empty() {
        return;
    }
    let said = match v.length {
        Some(_) => tr!("inspector.dimension.typed_over", length = measured),
        None => tr!("inspector.dimension.typed_over_lost").to_string(),
    };
    ui.add(egui::Label::new(w::rich(ui, &said, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.warning))).wrap());
    let read_only = (!ed.writable).then_some(tr!("commands.actions.the_project_is_read_only"));
    let r = w::button(ui, tr!("inspector.dimension.use_measured"), false, read_only);
    ecad_widgets::prim::author_id(&r, MEASURED);
    if r.clicked() {
        todo.push(("dimension", with("text", json!(""))));
    }
}
