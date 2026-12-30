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
        let last = heading(&h, "On panel").expect("the last column is in view");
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

/// The headings of the list shown, from left to right, as its file has them.
fn first_row(csv: &str) -> Vec<String> {
    csv.lines().next().unwrap_or_default().split(',').map(str::to_string).collect()
}

/// Whether `these` stand in `all` in this order, with whatever else between them.
fn in_order(all: &[String], these: &[&str]) -> bool {
    let mut rest = all.iter();
    these.iter().all(|t| rest.any(|a| a == t))
}

#[test]
fn the_columns_of_each_list_start_in_one_order() {
    let (_tmp, mut h, _) = devices("one-order", (1920.0, 1080.0));
    let d = &h.state().panel.devices;
    let shown = first_row(&d.table.csv(&d.source));
    assert!(
        in_order(&shown, &["Tag", "Description", "Manufacturer", "Manufacturer Part No", "Location", "Function", "Qty", "Rating", "Symbols"]),
        "{shown:?}"
    );
    for tab in [ListsView::Wires, ListsView::Cables, ListsView::Plc, ListsView::IoList, ListsView::Reports] {
        h.state_mut().show_project_tab(tab);
        h.run_steps(8);
    }
    let r = h.state().dialogs.reports.as_ref().unwrap();
    let wires = first_row(&r.wires.table.csv(&r.wires.source));
    assert_eq!((wires.first(), wires.last()), (Some(&"Wire number".to_string()), Some(&"Page".to_string())), "{wires:?}");
    let cables = first_row(&r.cables.table.csv(&r.cables.source));
    assert_eq!((cables.first(), cables.last()), (Some(&"Cable".to_string()), Some(&"Checks".to_string())), "{cables:?}");
    let io = first_row(&r.io_list.table.csv(&r.io_list.source));
    assert!(in_order(&io, &["Channel", "Address", "Description", "PLC variable", "Page"]), "{io:?}");
    let parts = &r.list.parts;
    let shown = first_row(&parts.table.csv(&parts.source));
    assert!(in_order(&shown, &["Item", "Description", "Manufacturer", "Manufacturer Part No", "Qty", "Order qty", "Tags"]), "{shown:?}");
}

#[test]
fn a_devices_symbols_and_its_place_on_the_panel_are_two_columns_each_with_its_page() {
    use ecad_app::devices::list::{PAGES, PANEL, QTY};
    use ecad_electrical::devices::device_list::SymbolPage;
    use ecad_widgets::table::{Cell, TableSource as _, Words};
    let (_tmp, mut h, deltas) = devices("two-places", (1920.0, 1080.0));
    let source = &h.state().panel.devices.source;
    let text = |d, col| source.cell(d, col).text(&Words::default()).into_owned();
    let mut both = None;
    for d in source.keys() {
        let symbols = &source.row(*d).unwrap().entry.symbols;
        assert!(symbols.iter().all(|s| !s.place.contains('?')), "{symbols:?}");
        let on =
            |panel: bool| symbols.iter().filter(move |s| (s.page_type == SymbolPage::Panel) == panel).map(|s| s.place.as_str()).collect::<Vec<_>>();
        if !on(true).is_empty() && !on(false).is_empty() {
            assert_eq!((text(*d, PAGES), text(*d, PANEL)), (on(false).join(", "), on(true).join(", ")));
            assert!(matches!(source.cell(*d, PANEL), Cell::Read { go: true, .. }));
            both.get_or_insert((*d, symbols.iter().find(|s| s.page_type == SymbolPage::Panel).unwrap().clone()));
        }
    }
    let (d, footprint) = both.expect("the demo has a device drawn on a page and on the panel");
    assert_eq!(footprint.place, footprint.page_number, "a panel's page has no zones, so its number is the place");
    assert_eq!(text(d, QTY), "1");
    let of = first_row(&h.state().panel.devices.table.csv(source));
    let start =
        ["Tag", "Description", "Manufacturer", "Manufacturer Part No", "Location", "Function", "Qty", "Include in BOM", "Rating", "Current drawn"];
    assert_eq!(of[..start.len()], start, "{of:?}");
    assert_eq!(of[of.len() - 2..], ["Symbols", "On panel"], "{of:?}");
    assert!(!of.iter().any(|t| t == "To draw"));
    let _ = take(&h, &deltas, "devices-two-places.png");

    // The go-to of each goes to its own page.
    h.state_mut().panel.devices.filter = source_tag(&h, d);
    h.run_steps(4);
    let col = heading(&h, "On panel").unwrap();
    let row = h.query_all_by_role(Role::Row).next().unwrap().rect();
    let at = pos2(col.left() + 14.0, row.center().y);
    move_to(&mut h, at);
    button(&mut h, at, true);
    button(&mut h, at, false);
    h.run_steps(6);
    assert_eq!(h.state().panel.active, Some(footprint.page));
}

fn source_tag(h: &H, d: ecad_model::DeviceId) -> String {
    h.state().panel.devices.source.row(d).unwrap().entry.shown().unwrap()
}

#[test]
fn the_parts_list_has_the_supplier_and_the_unit() {
    let (_tmp, mut h, _) = devices("parts-list", (1920.0, 1080.0));
    h.state_mut().show_project_tab(ListsView::Reports);
    h.run_steps(8);
    let parts = &h.state().dialogs.reports.as_ref().unwrap().list.parts;
    let shown = first_row(&parts.table.csv(&parts.source));
    let start = ["Item", "Description", "Manufacturer", "Manufacturer Part No", "Supplier", "Supplier Part No"];
    assert_eq!(shown[..start.len()], start, "{shown:?}");
    assert!(in_order(&shown, &["Supplier Part No", "Qty", "Unit", "Order qty", "Tags"]), "{shown:?}");
}
