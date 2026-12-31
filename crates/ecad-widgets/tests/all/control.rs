//! The boxes for text: their edge in each theme.

use ecad_widgets::control::{TextArea, TextEntry};
use ecad_widgets::prim::Look;
use ecad_widgets::{Theme, set_theme};
use egui::{Shape, Stroke};

use crate::common::harness;

/// The box for several lines has the edge of a one-line field, at rest, under the pointer and when it is off.
#[test]
fn the_box_for_a_longer_text_has_the_edge_of_a_one_line_field() {
    for theme in Theme::all() {
        set_theme(theme);
        let s = theme.shell();
        for (look, on) in [(Look::Auto, true), (Look::Hover, true), (Look::Focus, true), (Look::Auto, false)] {
            let edges = |area: bool| {
                let show = move |ui: &mut egui::Ui, text: &mut String| {
                    ui.add_enabled_ui(on, |ui| {
                        if area { TextArea::new(text, "Text").look(look).show(ui) } else { TextEntry::new(text, "Text").look(look).show(ui) }
                    });
                };
                edges_in(&harness(show, String::new()))
            };
            let (area, entry) = (edges(true), edges(false));
            assert!(!entry.is_empty(), "{} {look:?}, on: {on}", s.name);
            assert_eq!(area, entry, "{}, {look:?}, on: {on}", s.name);
        }
    }
    set_theme(Theme::DARK);
}

/// The outlines of the boxes drawn in the last frame.
fn edges_in(h: &egui_kittest::Harness<'_, impl Sized>) -> Vec<Stroke> {
    let outline = |shape: &Shape| if let Shape::Rect(r) = shape { Some(r.stroke).filter(|s| s.width > 0.0) } else { None };
    h.output().shapes.iter().filter_map(|c| outline(&c.shape)).collect()
}
