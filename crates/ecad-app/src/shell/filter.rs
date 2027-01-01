//! The selection filter: its button and menu in the bottom bar, and zooming to what is selected.
//!
//! # Semantics
//! The button is lit while a kind is left out, with the kinds in words beside it. The menu has a tick a kind, **Only** beside
//! each, and **All**. The filter lasts until it is changed or the app is closed, over every page.

use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_engine::pointer::filter::{Class, Filter, left_out};
use ecad_text_macros::tr;
use ecad_widgets::Icon;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::app::App;
use crate::shell::bar;

/// The button's accessible name.
pub const FILTERS: &str = "Filters";
/// Left clear round the selection by zoom to selection, in mm.
const ROUND_SELECTION: f64 = 10.0;
const MENU_W: f32 = 230.0;
const GLYPH: f32 = 12.0;

fn word(c: Class) -> &'static str {
    match c {
        Class::Symbols => tr!("library.browser.symbols"),
        Class::Wires => tr!("devices.renumber_dialog.wires"),
        Class::Texts => tr!("properties.texts"),
        Class::Shapes => tr!("shell.ribbon.shapes"),
        Class::Cables => tr!("devices.renumber_dialog.cables"),
    }
}

/// The filter in words, by its shorter side; `None` while it takes everything.
fn words(f: Filter) -> Option<String> {
    let list = |takes: bool| Class::ALL.into_iter().filter(|c| f.takes(*c) == takes).map(word).collect::<Vec<_>>();
    let (takes, without) = (list(true), list(false));
    Some(match (takes.len(), without.len()) {
        (_, 0) => return None,
        (0, _) => tr!("shell.filter.nothing").to_string(),
        (n, m) if n <= m => tr!("shell.filter.only", kinds = takes.join(", ")),
        _ => tr!("shell.filter.without", kinds = without.join(", ")),
    })
}

/// The width of the button with its words.
pub(crate) fn width(ui: &egui::Ui, f: Filter, button: f32) -> f32 {
    button + words(f).map_or(0.0, |w| bar::text_width(ui, &w, ui_type::SMALL) + space::S)
}

/// The button at `r`, and its menu.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, r: Rect) {
    let s = ecad_widgets::SHELL;
    let words = words(t.shell.filter);
    let on = words.is_some();
    let name = crate::text::label(FILTERS);
    let button = bar::hit_with(ui, r, egui::Id::unique("ecad.status.filter"), name, on, false, true).on_hover_text(tr!("shell.filter.what_it_does"));
    let icon = Rect::from_center_size(pos2(r.left() + r.height() / 2.0, r.center().y), egui::Vec2::splat(GLYPH));
    ecad_widgets::icons::paint(ui.painter(), icon, Icon::Filter, ecad_widgets::color(if on { s.accent } else { s.text_2 }));
    if let Some(words) = words {
        bar::text_at(ui, r.left() + r.height(), r.center().y, &words, ui_type::SMALL, ecad_widgets::color(s.accent_text));
    }
    // A menu opened in the frame of the click that asked for it would take that click as one beside it.
    let open = t.shell.open_filter && !ui.input(|i| i.pointer.any_click());
    if open {
        t.shell.open_filter = false;
    } else if t.shell.open_filter {
        ui.ctx().request_repaint();
    }
    egui::Popup::menu(&button)
        .open_memory(open.then_some(egui::SetOpenCommand::Bool(true)).or_else(|| button.clicked().then_some(egui::SetOpenCommand::Toggle)))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(MENU_W);
            ui.label(egui::RichText::new(tr!("shell.filter.what_it_does")).small().color(ecad_widgets::color(s.text_3)));
            for c in Class::ALL {
                ui.horizontal(|ui| {
                    let mut takes = t.shell.filter.takes(c);
                    if ecad_widgets::prim::Checkbox::new(&mut takes, word(c)).show(ui).changed() {
                        t.shell.filter.set(c, takes);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let only = ui.small_button(tr!("shell.filter.only_this"));
                        only.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, tr!("shell.filter.only", kinds = word(c).to_string()))
                        });
                        if only.clicked() {
                            t.shell.filter = Filter::default();
                            Class::ALL.into_iter().filter(|x| *x != c).for_each(|x| t.shell.filter.set(x, false));
                        }
                    });
                });
            }
            ui.separator();
            if ui.add_enabled(t.shell.filter.is_on(), egui::Button::new(tr!("devices.renumber_dialog.all")).min_size(vec2(MENU_W, 0.0))).clicked() {
                t.shell.filter = Filter::default();
            }
        });
}

impl App {
    /// Tells the page view which objects of the page shown the filter leaves out; found again only when the page, its
    /// drawing or the filter has changed.
    pub(crate) fn leave_out_filtered(&mut self) {
        // There every object is left out ([`crate::simulation`]).
        if self.simulation_shown() {
            return;
        }
        let filter = self.shell.filter;
        let of = self.cad.session.state().ok().filter(|_| filter.is_on()).map(|st| (st.uid, st.revision, filter));
        if of == self.shell.filtered {
            return;
        }
        self.shell.filtered = of;
        let out = match (of, self.project.clone()) {
            (Some((uid, ..)), Some(p)) => p.read(&mut self.cad.session, |p, s| {
                s.doc(uid).map(|d| left_out(p, uid, filter, d.doc.model.iter().map(|e| &**e))).unwrap_or_default()
            }),
            _ => Ok(Default::default()),
        };
        self.cad.session.left_out = out.unwrap_or_default();
        // The object lit under the pointer may be one of them.
        self.cad.canvas.hover = self.cad.canvas.hover.filter(|h| !self.cad.session.left_out.contains(h));
    }

    /// Fits what is selected in the part of the drawing shown that no card covers. `false`: nothing is selected.
    pub fn zoom_to_selection(&mut self) -> bool {
        let Some(rect) = self.shell.slots.map(|s| s.clear()) else { return false };
        let Some(cad) = self.canvas_shown() else { return false };
        let Ok(d) = cad.session.doc() else { return false };
        let picked = cad.session.selection();
        let b = picked.iter().filter_map(|h| d.entity(*h)).fold(Bounds2::default(), |b, e| b.union(&ecad_canvas::doc::entity_bounds(d, e, 0)));
        if b.is_empty() {
            return false;
        }
        let round = Vec2::new(ROUND_SELECTION, ROUND_SELECTION);
        self.fit_bounds(Bounds2::new(b.min - round, b.max + round), rect)
    }
}
