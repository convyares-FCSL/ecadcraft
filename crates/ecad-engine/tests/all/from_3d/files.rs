//! Which file is the panel's drawing, and one that came in parts: joined, or refused in words, never half read.

use std::sync::Arc;

use ecad_engine::from_3d::Source;
use ecad_engine::underlay::exchange_folder::PART_BYTES;
use serde_json::{Value, json};

use super::{Panel, move_to, written};

/// A design with so much left out that its file is longer than `parts - 1` parts.
fn long(p: &mut Panel, parts: usize) -> Value {
    let mut d = p.design();
    let name = "n".repeat(230);
    let n = (parts - 1) * PART_BYTES / 260 + 200;
    d["left_out"] = (0..n).map(|i| json!({"name": format!("{name} {i}"), "why": "no_device", "device": null})).collect();
    d
}

/// Writes `bytes` as the plugin does, in parts; how many.
fn send_in_parts(p: &mut Panel, bytes: &[u8]) -> usize {
    let parts: Vec<&[u8]> = bytes.chunks(PART_BYTES).collect();
    for (i, part) in parts.iter().enumerate() {
        let name = if i == 0 { "+CP1.panel-drawing.json".to_string() } else { format!("+CP1.panel-drawing.{}.json", i + 1) };
        let file = p.file(&name);
        std::fs::write(file, part).unwrap();
    }
    parts.len()
}

#[test]
fn a_drawing_in_three_parts_is_one_and_an_older_longer_ones_last_part_is_not_read() {
    let mut p = Panel::new("from3d-parts", 7201);
    let d = long(&mut p, 3);
    assert_eq!(send_in_parts(&mut p, &written(&d)), 3);
    let info = p.info().unwrap();
    assert_eq!(info["left_out"].as_array().unwrap().len(), d["left_out"].as_array().unwrap().len());
    let shorter = long(&mut p, 2);
    assert_eq!(send_in_parts(&mut p, &written(&shorter)), 2);
    assert!(p.file("+CP1.panel-drawing.3.json").is_file(), "left by the longer one");
    let info = p.info().unwrap();
    assert_eq!(info["left_out"].as_array().unwrap().len(), shorter["left_out"].as_array().unwrap().len());
}

#[test]
fn a_part_missing_or_of_another_sending_is_refused_and_nothing_changes() {
    let mut p = Panel::new("from3d-halves", 7202);
    let d = long(&mut p, 3);
    let first = written(&d);
    send_in_parts(&mut p, &first);
    let last = p.file("+CP1.panel-drawing.3.json");
    std::fs::remove_file(&last).unwrap();
    let steps = p.steps();
    let e = p.update().unwrap_err();
    assert!(e.contains("part 3 of it is missing"), "{e}");

    // The same panel sent again, and only its first parts there.
    let mut moved = d.clone();
    let k1 = p.k[0];
    move_to(&mut moved, k1, 330.0);
    // Something in the last part differs too; were it the same, the parts would be one whole file.
    moved["left_out"].as_array_mut().unwrap().last_mut().unwrap()["name"] = json!("Earth bar");
    let second = written(&moved);
    send_in_parts(&mut p, &second);
    std::fs::write(&last, &first[2 * PART_BYTES..]).unwrap();
    let e = p.update().unwrap_err();
    assert!(e.contains("two sendings"), "{e}");
    assert_eq!(p.steps(), steps);

    std::fs::write(&last, &second[2 * PART_BYTES..]).unwrap();
    assert!(p.info().is_ok());
}

#[test]
fn the_newest_drawing_of_the_enclosure_is_taken_whatever_its_name_and_never_anothers() {
    let mut p = Panel::new("from3d-names", 7203);
    let e = p.info().unwrap_err();
    assert!(e.contains("No drawing of +CP1 came from 3D yet"), "{e}");

    // Another enclosure's, lying under this one's name.
    let mut other = p.design();
    let id = format!("enc-{}", "0".repeat(31) + "9");
    other["enclosure"]["id"] = json!(id);
    p.send(&other);
    let e = p.info().unwrap_err();
    assert!(e.contains("No drawing of +CP1"), "{e}");

    // This one's under the name its location had.
    let d = p.design();
    let file = p.file("+OLD.panel-drawing.json");
    std::fs::write(file, written(&d)).unwrap();
    assert_eq!(p.info().unwrap()["changes"], json!([]));

    // A file under its own name that ends too soon is said to be so, not passed over for the older one.
    let file = p.file("+CP1.panel-drawing.json");
    std::fs::write(&file, &written(&d)[..500]).unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
    let e = p.update().unwrap_err();
    assert!(!e.contains("No drawing"), "{e}");
}

#[test]
fn a_program_with_no_folder_says_that_a_person_sets_it() {
    let mut p = Panel::new("from3d-nofolder", 7204);
    let d = p.design();
    p.send(&d);
    p.h.cfg(|p| p.storage.exchange_folder = None);
    for e in [p.info().unwrap_err(), p.update().unwrap_err()] {
        assert!(e.contains("A person sets it"), "{e}");
    }
}

/// The window reads the drawing off its thread and hands it over; the command takes it for the drawing it names only.
#[test]
fn a_drawing_handed_over_is_taken_for_the_one_it_is_and_no_other() {
    let (mut p, mut d) = Panel::linked("from3d-handed", 7405);
    let e = p.enclosure;
    let k = p.k[0];
    let source = p.h.p(|p| Source::of(p, e));
    let before = source.drawings_now();
    move_to(&mut d, k, 140.0);
    p.send(&d);
    assert_ne!(source.drawings_now(), before, "another one lies there");
    let first = Arc::new(source.sent().unwrap().drawing.unwrap());

    // The file is gone: only the one handed over is left to take.
    std::fs::remove_file(p.file("+CP1.panel-drawing.json")).unwrap();
    let given = first.clone();
    p.h.cfg(|p| p.storage.from_3d.drawing = Some(given));
    p.h.run("panelfrom3d", json!({"location": "+CP1", "drawing": first.fingerprint.0})).unwrap();
    assert_eq!(p.x(k), 140.0);
    assert!(p.h.p(|p| p.storage.from_3d.said.is_some() && p.storage.from_3d.drawing.is_none()));

    move_to(&mut d, k, 150.0);
    p.send(&d);
    p.h.cfg(|p| p.storage.from_3d.drawing = Some(first));
    p.update().unwrap();
    assert_eq!(p.x(k), 150.0, "none was named: the newest in the folder");
}

#[test]
fn a_layout_page_keeps_its_device_detail_and_no_other_page_has_one() {
    let mut p = Panel::new("from3d-detail", 7406);
    let pages: Vec<_> = p.h.doc().pages().iter().map(|(id, x)| (*id, x.kind.enclosure().is_some())).collect();
    let layout = pages.iter().find(|x| x.1).unwrap().0;
    let schematic = pages.iter().find(|x| !x.1).unwrap().0;
    let v = p.h.run("pageprops", json!({"page": layout})).unwrap();
    assert_eq!(v["device_detail"], "automatic");
    let v = p.h.run("pageprops", json!({"page": layout, "device_detail": "off"})).unwrap();
    assert_eq!(v["device_detail"], "off");
    p.h.run("u", json!({})).unwrap();
    assert_eq!(p.h.run("pageprops", json!({"page": layout})).unwrap()["device_detail"], "automatic");
    let said = p.h.run("pageprops", json!({"page": schematic, "device_detail": "off"})).unwrap_err();
    assert!(said.contains("Only a panel layout page has a device detail."), "{said}");
}
