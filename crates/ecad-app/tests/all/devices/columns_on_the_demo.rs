//! On the demo's Devices, a column is dragged by its heading, a wide list scrolls sideways with the tag in view, and two chips
//! are joined. The guide: docs/user/workspace.md, "Columns" and "The lists". Pictures go to `ECAD_TESTER_SHOTS`.

use ecad_app::shell::ListsView;
use eframe::egui::{self, Modifiers, PointerButton, Pos2, Rect, accesskit::Role, pos2, vec2};
use egui_kittest::kittest::Queryable as _;

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::take;
use crate::shell::on_the_demo::H;

fn devices(tag: &str, size: (f32, f32)) -> (tempfile::TempDir, H, Deltas) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-on-demo-{tag}-")).tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas = Deltas::default();
    // The harness keeps 8 px at each side of the window.
    let mut h = crate::common::harness(crate::common::Opts::new().size(size.0 + 16.0, size.1 + 16.0).deltas(Some(deltas.clone())));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(8);
    (tmp, h, deltas)
}

fn heading(h: &H, title: &str) -> Option<Rect> {
    h.query_by_role_and_label(Role::ColumnHeader, title).map(|n| n.rect())
}

fn move_to(h: &mut H, at: Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.step();
}

fn button(h: &mut H, pos: Pos2, pressed: bool) {
    h.event(egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.step();
}

#[test]
fn a_column_is_moved_the_list_scrolled_and_two_chips_joined() {
    for size in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let (_tmp, mut h, deltas) = devices("columns", size);
        let named = |what: &str| format!("{what}-{}x{}.png", size.0, size.1);
        let _ = take(&h, &deltas, &named("1-devices"));

        // Location goes before Description, with a mark while it is held.
        let (from, to) = (heading(&h, "Location").unwrap().center(), heading(&h, "Description").unwrap());
        let at = pos2(to.left() + 30.0, to.center().y + 4.0);
        move_to(&mut h, from);
        button(&mut h, from, true);
        move_to(&mut h, from + (at - from) * 0.5);
        move_to(&mut h, at);
        h.step();
        let _ = take(&h, &deltas, &named("2-dragged"));
        button(&mut h, at, false);
        h.run_steps(3);
        let left = |h: &H, title: &str| heading(h, title).unwrap().left();
        assert!(left(&h, "Tag") < left(&h, "Location") && left(&h, "Location") < left(&h, "Description"), "{size:?}");
        assert!(h.state().panel.devices.table.csv(&h.state().panel.devices.source).starts_with("Tag,Location,Description"));

        // To the right as far as it goes: the tag is where it was.
        let tag = heading(&h, "Tag").unwrap();
        move_to(&mut h, tag.center() + vec2(200.0, 120.0));
        for _ in 0..6 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(-700.0, 0.0),
                modifiers: Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.run_steps(6);
        }
        assert_eq!(heading(&h, "Tag"), Some(tag), "{size:?}");
        let last = heading(&h, "To draw").expect("the last column is in view");
        assert!(last.left() > tag.right() && last.right() <= size.0, "{last:?}");
        assert!(heading(&h, "Location").is_none_or(|r| r.left() < tag.right()) || size.0 > 1900.0, "scrolled");
        let _ = take(&h, &deltas, &named("3-scrolled"));

        let source = &h.state().panel.devices.source;
        let of = |h: &H, i: usize| h.state().panel.devices.table.view.chip_count(i);
        use ecad_widgets::table::TableSource as _;
        let both = [1, 2].map(|i| (source.chips()[i], of(&h, i)));
        for (chip, n) in both {
            h.get_by_label(&format!("{chip} {n}")).click();
            h.run_steps(3);
        }
        let shown = |h: &H| h.state().panel.devices.table.view.item_count();
        let all = shown(&h);
        h.get_by_label("Any of these").click();
        h.run_steps(3);
        assert!(all <= both[0].1.min(both[1].1) && shown(&h) >= both[0].1.max(both[1].1), "{all} of both, {} of either", shown(&h));
        let _ = take(&h, &deltas, &named("4-any-of-these"));
    }
}
