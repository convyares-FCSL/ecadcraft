//! The boxes for text: the room they take beside and under other controls, and their edge in each theme.

use ecad_widgets::control::{TextArea, TextEntry, ValueBox};
use ecad_widgets::prim::Look;
use ecad_widgets::{Theme, set_theme};
use egui::{Align, Layout, Rect, Shape, Stroke};

use crate::common::harness;

/// A box takes the whole of its room, whatever it shows beside its text: what comes after it stands one gap from its edge, on its
/// right, on its left and under it.
#[test]
fn what_comes_after_a_text_field_stands_one_gap_from_its_box() {
    const GAP: f32 = 6.0;
    let entries: [(&str, for<'a> fn(TextEntry<'a>) -> TextEntry<'a>); 3] =
        [("plain", |e| e), ("with a hint", |e| e.hint("from the wire type")), ("a number", |e| e.number("mm"))];
    let layouts =
        [("right", Layout::left_to_right(Align::Center)), ("left", Layout::right_to_left(Align::Center)), ("under", Layout::top_down(Align::Min))];
    for (what, entry) in entries {
        for (side, layout) in layouts {
            // Where the next control stands, after a field and after a box that is no field.
            let after = |field: bool| {
                let show = move |ui: &mut egui::Ui, next: &mut Rect| {
                    ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
                    ui.with_layout(layout, |ui| {
                        if field {
                            entry(TextEntry::new(&mut "12".to_string(), "Field")).width(200.0).show(ui);
                        } else {
                            ValueBox::new("12", "Box").width(200.0).show(ui);
                        }
                        *next = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover()).0;
                    });
                };
                *harness(show, Rect::NOTHING).state()
            };
            let (field, other) = (after(true), after(false));
            assert!((field.min - other.min).length() < 0.5, "{what}, on its {side}: {field:?} after the field, {other:?} after another box");
        }
    }
}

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
