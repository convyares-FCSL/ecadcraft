//! "Properties" in `docs/user/workspace.md`: a box in the panel beside Terminals, Wires and Potentials takes typing or a
//! pick; a value that is only read there has no box.

use super::on_the_demo::{H, demo};
use ecad_app::shell::cards::Card;
use ecad_app::shell::{Tab, Workspace};
use ecad_widgets::tokens::{radius, size};
use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Key, Rect, Shape};
use egui_kittest::Node;
use egui_kittest::kittest::{NodeT, Queryable};

/// The panel's body.
fn body(h: &H) -> Rect {
    h.state().shell.slots.expect("a frame was drawn").bodies[Card::Device.index()].expect("the panel is open")
}

/// The boxes drawn in the panel as a field is: a field's corners and height, with an edge.
fn boxes(h: &H) -> Vec<Rect> {
    let (panel, corner) = (body(h), ecad_widgets::style::corner(radius::FIELD));
    let all = h.output().shapes.iter().filter_map(|c| match &c.shape {
        Shape::Rect(r) if r.corner_radius == corner && r.stroke.width > 0.0 => Some((r.rect, c.clip_rect)),
        _ => None,
    });
    let shown = all.filter(|(r, clip)| panel.contains_rect(*r) && clip.contains_rect(*r) && (r.height() - size::CONTROL_SMALL).abs() < 0.5);
    shown.map(|(r, _)| r).collect()
}

/// The words of the values shown in the panel.
fn values(h: &H) -> Vec<String> {
    let panel = body(h);
    let labels = h.query_all_by_role(Role::Label).filter(|n| panel.contains_rect(n.rect()));
    labels.filter_map(|n| n.accesskit_node().label().or_else(|| n.accesskit_node().value())).collect()
}

#[test]
fn a_box_beside_terminals_wires_and_potentials_takes_typing() {
    let (_tmp, mut h, _) = demo("boxes");
    h.set_size(eframe::egui::vec2(1920.0, 1600.0));
    for (workspace, tab, read, set) in [
        (Workspace::Terminals, Tab::Strips, &["Level"][..], &["Position", "Terminal type"][..]),
        (Workspace::Wiring, Tab::Wires, &["From", "To", "Cable"], &["Number", "Potential", "Wire type", "Colour", "Size"]),
        (Workspace::Wiring, Tab::Potentials, &["Wires", "Current drawn"], &["Name", "Description", "Kind", "Supply", "Prefix"]),
    ] {
        h.state_mut().choose_workspace(workspace);
        h.state_mut().shell.state.set_tab(tab);
        h.run_steps(6);
        let t = h.state_mut();
        match tab {
            Tab::Strips => {
                let r = t.dialogs.reports.as_mut().unwrap();
                r.strips_focus = false;
                let k = r.connection_points.table.view.visible_keys()[0];
                r.connection_points.table.selection.set([k]);
            }
            Tab::Wires => t.dialogs.reports.as_mut().unwrap().wires.table.selection.set([0]),
            _ => t.settings.potentials.table.selection.set([0]),
        }
        h.run_steps(6);
        let shown = values(&h);
        for label in read {
            assert!(shown.iter().any(|w| w.starts_with(&format!("{label}: "))), "{tab:?}: {label} is read: {shown:?}");
        }
        for label in set {
            let (panel, boxes) = (body(&h), boxes(&h));
            let named = |n: &Node| n.accesskit_node().label().is_some_and(|l| l == *label || l.starts_with(&format!("{label}: ")));
            let in_a_box = |n: &Node| panel.contains_rect(n.rect()) && boxes.iter().any(|b| b.expand(1.0).contains(n.rect().center()));
            let field = [Role::TextInput, Role::Button].into_iter().flat_map(|r| h.query_all_by_role(r)).any(|n| named(&n) && in_a_box(&n));
            assert!(field, "{tab:?}: {label} is set in a box: {shown:?}");
        }
        for at in boxes(&h) {
            // What stands in the box: an entry that takes what is typed, or a choice that opens its list.
            let field = |n: &Node| at.expand(1.0).contains(n.rect().center()) && !n.accesskit_node().is_disabled();
            let choice = h.query_all_by_role(Role::Button).find(field).map(|n| n.click());
            if choice.is_some() {
                h.run_steps(2);
                assert!(eframe::egui::Popup::is_any_open(&h.ctx), "{tab:?}: the choice at {at:?} opens no list: {shown:?}");
                h.key_press(Key::Escape);
                h.run_steps(2);
                continue;
            }
            let entry = |h: &H| h.query_all_by_role(Role::TextInput).find(field).map(|n| n.accesskit_node().value());
            let before = entry(&h);
            assert!(before.is_some(), "{tab:?}: the box at {at:?} takes no typing: {shown:?}");
            h.query_all_by_role(Role::TextInput).find(field).unwrap().click();
            h.run_steps(2);
            h.event(Event::Text("7".into()));
            h.run_steps(2);
            assert_ne!(entry(&h), before, "{tab:?}: the box at {at:?} kept what it said");
            h.key_press(Key::Escape);
            h.run_steps(2);
        }
    }
}
