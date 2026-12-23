//! A protective device's own rated current in Project ▸ Devices' Current column, on the demo.

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_app::devices::list::CURRENT;
use ecad_widgets::table::{Dir, TableSource as _, Words};
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

fn current(h: &mut H, tag: &str) -> String {
    let c = doc(h).components_tagged(tag)[0];
    h.state().panel.devices.source.cell(c, CURRENT).text(&Words::default()).into_owned()
}

/// Each breaker, fuse and overload relay says its rated current or setting range with its curve or class, in the
/// drawing's words and without the rest of its rating; one with no rating says no more than any other device. The
/// column sorts by the current and the filter finds it.
#[test]
fn the_devices_list_shows_sorts_and_finds_what_protection_is_rated_at() {
    let (_tmp, mut h, _) = demo("rated-current");
    h.state_mut().cad.run("newpage", json!({"title": "Fuses"})).unwrap();
    let devices = [("mcb1", "F50", "B16 6kA"), ("mcb1", "F51", "C6"), ("fuse", "F52", "100 A gG"), ("mcb1", "F53", ""), ("fusebank4", "F54", "")];
    for (i, (symbol, tag, rating)) in devices.into_iter().enumerate() {
        let at = [60 + 60 * i, 200];
        let id = h.state_mut().cad.run("place", json!({"symbol": symbol, "at": at, "tag": tag})).unwrap()["device"].clone();
        let set = |h: &mut H, key: &str, value: &str| {
            h.state_mut().cad.run("setprop", json!({"device": id, "key": key, "value": value})).unwrap();
        };
        if !rating.is_empty() {
            set(&mut h, "rating", rating);
        }
        if symbol == "fusebank4" {
            for (fuse, rating) in [("rating.1", "2 A"), ("rating.2", "2 A"), ("rating.3", "4 A")] {
                set(&mut h, fuse, rating);
            }
        }
    }
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(6);

    assert_eq!(current(&mut h, "-F50"), "curve B, 16 A", "no breaking capacity");
    assert_eq!(current(&mut h, "-F52"), "100 A, gG");
    assert_eq!(current(&mut h, "-F54"), "2 A; 4 A", "a bank's fuses, each rating once");
    assert_eq!(current(&mut h, "-F11"), "2.5–4 A, class 10", "an overload relay's setting range");
    assert_eq!(current(&mut h, "-Q11"), "2.5–4 A", "a motor circuit breaker's setting range");
    assert_eq!(current(&mut h, "-F53"), current(&mut h, "-K01"), "not rated: as any device with no current");

    let tagged = |h: &mut H, tag: &str| doc(h).components_tagged(tag)[0];
    let ids = ["-F54", "-F51", "-F50", "-F52", "-F53"].map(|t| tagged(&mut h, t));
    let d = &mut h.state_mut().panel.devices;
    d.table.view.set_sort(&d.source, Some((CURRENT, Dir::Asc)));
    let order: Vec<_> = d.table.view.visible_keys().into_iter().filter(|c| ids.contains(c)).collect();
    assert_eq!(order, ids, "by the current (a bank by its largest fuse), then those without one");

    h.get_by_label("Filter Devices").focus();
    h.run_steps(1);
    h.get_by_label("Filter Devices").type_text("16A");
    h.run_steps(4);
    assert_eq!(h.state().panel.devices.table.view.visible_keys(), [ids[2]], "typed with or without the space");
}
