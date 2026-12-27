//! The Views section of a panel layout page's Properties: which sides of the enclosure the page shows, one tick each, with what stands
//! there, and **New page with these views**. A tick is one `pageprops` step; it takes a view off the page, never what stands on it.
//!
//! Excluded: a page of a part of one face, which has no views to choose.

use std::collections::BTreeSet;

use ecad_electrical::panel::checks::OnFace;
use ecad_model::objects::panel::{DepthFrom, Enclosure, Face, FaceCorner, View, ViewSet};
use ecad_model::{Document, EnclosureId, PageId, Word};
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::prim;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

/// The stable id of a view's tick, followed by `.<view>` (`right-outside`).
pub const VIEW: &str = "ecad.panel.view";
/// The stable id of **New page with these views**.
pub const NEW_PAGE: &str = "ecad.panel.view.new_page";

/// The stable ids of **Dimension the holes** and of the corner they are measured from.
pub const HOLES: &str = "ecad.panel.holes";
pub const HOLES_FROM: &str = "ecad.panel.holes.from";

/// The list's groups of faces, each in the order it is listed; the depth views follow them.
const INSIDE: [Face; 6] = [Face::Plate, Face::LeftInside, Face::RightInside, Face::TopInside, Face::BottomInside, Face::DoorInside];
const OUTSIDE: [Face; 6] = [Face::DoorOutside, Face::LeftOutside, Face::RightOutside, Face::TopOutside, Face::BottomOutside, Face::BackOutside];

const DEPTH: [DepthFrom; 2] = [DepthFrom::Left, DepthFrom::Right];

/// One line of the list.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    view: View,
    shown: bool,
    /// What stands on its face; `None` for a depth view, which has nothing of its own.
    on: Option<OnFace>,
    /// Something is on it that no page shows.
    unseen: bool,
}

/// The views page `page` can show, and what stands on each.
#[derive(Debug, Clone, PartialEq)]
pub struct Views {
    page: PageId,
    /// The enclosure's location tag (`+CP1`).
    code: String,
    shown: ViewSet,
    holes_from: Option<FaceCorner>,
    lines: Vec<Line>,
}

impl Views {
    /// Those of `page`, which shows the whole faces `shown` of enclosure `e`, with the holes dimensioned from `holes_from`. An enclosure with no door has no line for one.
    pub(crate) fn of(doc: &Document, page: PageId, e: EnclosureId, enc: &Enclosure, shown: ViewSet, holes_from: Option<FaceCorner>) -> Views {
        let on = ecad_electrical::panel::checks::on_faces(doc, e);
        let unseen: BTreeSet<Face> = ecad_electrical::panel::checks::faces_not_shown(doc, e, enc).into_iter().map(|(f, _)| f).collect();
        let line = |face: Face| Line {
            view: View::Face(face),
            shown: shown.has(View::Face(face)),
            on: Some(on.get(&face).copied().unwrap_or_default()),
            unseen: unseen.contains(&face),
        };
        let lines = INSIDE.into_iter().chain(OUTSIDE).filter(|f| enc.face(*f).is_some()).map(line);
        let depth = DEPTH.into_iter().map(View::Depth).map(|view| Line { view, shown: shown.has(view), on: None, unseen: false });
        let lines = lines.chain(depth).collect();
        Views { page, code: ecad_electrical::panel::checks::code(doc, enc), shown, holes_from, lines }
    }

    /// How many are shown, in words.
    pub(crate) fn summary(&self) -> String {
        tr!("panels.views.n_shown", n = self.shown.len() as u64)
    }

    /// The list; the command line a click asks for.
    pub(crate) fn show(&self, ui: &mut egui::Ui, writable: bool) -> Option<String> {
        let s = ecad_widgets::SHELL;
        let small = |words: &str, colour| egui::RichText::new(words).size(ui_type::SMALL.size).color(ecad_widgets::color(colour));
        let mut out = None;
        let groups = [
            (tr!("panels.views.inside"), INSIDE.map(View::Face).to_vec()),
            (tr!("panels.views.outside"), OUTSIDE.map(View::Face).to_vec()),
            (tr!("panels.views.depth"), DEPTH.map(View::Depth).to_vec()),
        ];
        for (group, views) in groups {
            ui.label(small(group, s.text_2));
            for line in self.lines.iter().filter(|l| views.contains(&l.view)) {
                ui.horizontal(|ui| {
                    let mut on = line.shown;
                    // The last one stays: a page shows at least one view.
                    let last = line.shown && self.shown.len() == 1;
                    let r = ui
                        .add_enabled_ui(writable && !last, |ui| prim::Checkbox::new(&mut on, name(line.view)).name(view_word(line.view)).show(ui))
                        .inner;
                    prim::author_id(&r, &format!("{VIEW}.{}", line.view.word()));
                    let r = if last { r.on_disabled_hover_text(tr!("panels.views.at_least_one")) } else { r };
                    if r.changed() {
                        let key = if on { "show" } else { "hide" };
                        out = Some(format!("pageprops {}", serde_json::json!({"page": self.page.hex(), key: [line.view.word()]})));
                    }
                    let Some((words, colour)) = stands(line) else { return };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(small(&words, if line.unseen { s.warning } else { colour }))
                    });
                });
            }
            ui.add_space(space::XS);
        }
        out = self.holes(ui, writable).or(out);
        ui.add_space(space::XS);
        let r = ui.add_enabled(writable, prim::Button::new(tr!("panels.views.new_page")).small()).on_hover_text(tr!("panels.views.new_page_hint"));
        prim::author_id(&r, NEW_PAGE);
        if r.clicked() {
            let views: Vec<&str> = self.shown.iter().map(View::word).collect();
            out = Some(format!("newpage {}", serde_json::json!({"location": self.code, "views": views})));
        }
        out
    }

    /// **Dimension the holes**, and once ticked the corner; the command line a change asks for. It is for a page of one view.
    fn holes(&self, ui: &mut egui::Ui, writable: bool) -> Option<String> {
        let set = |corner: Option<FaceCorner>| format!("pageprops {}", serde_json::json!({"page": self.page.hex(), "holes_from": corner}));
        // A depth view has no holes of its own to dimension.
        let one = self.shown.len() == 1 && self.shown.iter().all(|v| v.face().is_some());
        let mut on = self.holes_from.is_some();
        let tick = |ui: &mut egui::Ui| prim::Checkbox::new(&mut on, tr!("panels.views.holes")).show(ui);
        let r = ui.add_enabled_ui(writable && (one || self.holes_from.is_some()), tick).inner;
        prim::author_id(&r, HOLES);
        let hint = if one { tr!("panels.views.holes_hint") } else { tr!("panels.views.holes_one_view") };
        let r = r.on_hover_text(hint).on_disabled_hover_text(hint);
        if r.changed() {
            return Some(set(on.then_some(FaceCorner::BottomLeft)));
        }
        let now = self.holes_from?;
        if !one {
            let words = egui::RichText::new(tr!("panels.views.holes_one_view")).size(ui_type::SMALL.size);
            ui.label(words.color(ecad_widgets::color(ecad_widgets::SHELL.warning)));
            return None;
        }
        let corners =
            [tr!("panels.views.bottom_left"), tr!("panels.views.bottom_right"), tr!("panels.views.top_left"), tr!("panels.views.top_right")];
        let label = tr!("panels.views.holes_from");
        let mut k = FaceCorner::ALL.iter().position(|c| *c == now).unwrap_or(0);
        let picked = crate::inspector::widgets::row(ui, label, |ui| {
            Select::new(&mut k, &corners, label).author_id(HOLES_FROM).read_only(!writable).show(ui).changed()
        });
        FaceCorner::ALL.get(k).filter(|_| picked).map(|c| set(Some(*c)))
    }
}

/// What stands on the view of `line`, in words, and their colour; `None` for a depth view.
fn stands(line: &Line) -> Option<(String, ecad_model::palette::Color)> {
    let s = ecad_widgets::SHELL;
    let on = line.on?;
    let other = on.items + on.cut_outs;
    let words = match (on.devices, other) {
        (0, 0) => return Some(("\u{2013}".into(), s.text_3)),
        (0, n) => tr!("panels.n_item", n = n as u64),
        (n, _) => tr!("panels.views.n_device", n = n as u64),
    };
    Some((if line.unseen { tr!("panels.views.on_no_page", what = words) } else { words }, s.text_2))
}

/// The view's name in its group of the list.
fn name(view: View) -> &'static str {
    let face = match view {
        View::Face(face) => face,
        View::Depth(DepthFrom::Left) => return tr!("panels.views.from_the_left"),
        View::Depth(DepthFrom::Right) => return tr!("panels.views.from_the_right"),
    };
    match face {
        Face::Plate => tr!("panels.views.plate"),
        Face::DoorOutside | Face::DoorInside => tr!("inspector.panel_page.door"),
        Face::LeftOutside | Face::LeftInside => tr!("panels.views.left"),
        Face::RightOutside | Face::RightInside => tr!("panels.views.right"),
        Face::TopOutside | Face::TopInside => tr!("panels.views.top"),
        Face::BottomOutside | Face::BottomInside => tr!("panels.views.bottom"),
        Face::BackOutside => tr!("panels.views.back"),
    }
}

/// `view` in words of its own: `Right side (outside)`, `Depth, from the left`.
fn view_word(view: View) -> &'static str {
    match view {
        View::Face(face) => face_word(face),
        View::Depth(DepthFrom::Left) => tr!("panels.views.depth_from_the_left"),
        View::Depth(DepthFrom::Right) => tr!("panels.views.depth_from_the_right"),
    }
}

/// `face` in words of its own: `Plate`, `Right side (outside)`.
pub(crate) fn face_word(face: Face) -> &'static str {
    match face {
        Face::Plate => tr!("power.detail.plate"),
        Face::DoorOutside => tr!("panels.face.door_outside"),
        Face::DoorInside => tr!("panels.face.door_inside"),
        Face::LeftOutside => tr!("panels.face.left_outside"),
        Face::LeftInside => tr!("panels.face.left_inside"),
        Face::RightOutside => tr!("panels.face.right_outside"),
        Face::RightInside => tr!("panels.face.right_inside"),
        Face::TopOutside => tr!("panels.face.top_outside"),
        Face::TopInside => tr!("panels.face.top_inside"),
        Face::BottomOutside => tr!("panels.face.bottom_outside"),
        Face::BottomInside => tr!("panels.face.bottom_inside"),
        Face::BackOutside => tr!("panels.face.back_outside"),
    }
}
