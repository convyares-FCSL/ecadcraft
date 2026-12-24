//! Library ▸ Images on the demo project: a picture is added, renamed, replaced and removed from the list, which says
//! where each is used and goes there; and the look of the list (written only when `ECAD_TESTER_SHOTS` names a folder).

use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
use ecad_app::library::images::{KEEP, PATH, RESULT};
use ecad_app::shell::app::App;
use ecad_app::shell::{Tab, Workspace};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use std::path::Path;

use crate::common::{ById, Opts, harness};
use crate::pages::project_panel::{Deltas, doc, shot, shots};

type H = Harness<'static, App>;

fn write(path: &Path, format: Format, w: u32, h: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) {
    let bytes: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| pixel(x, y)).collect();
    let image = Image::from_u8(w, h, ChannelLayout::Rgba, bytes).unwrap();
    std::fs::write(path, encode(&image, format, &EncodeOptions::default()).unwrap()).unwrap();
}

/// A ring and a bar in blue on nothing.
fn logo(path: &Path) {
    write(path, Format::Png, 600, 240, |x, y| {
        let (dx, dy) = (f64::from(x) - 120.0, f64::from(y) - 120.0);
        let r = dx.hypot(dy);
        let on = (70.0..100.0).contains(&r) || (x > 260 && x < 560 && (90..150).contains(&y));
        if on { [20, 90, 170, 255] } else { [0; 4] }
    });
}

/// A shaded front of a device with a row of terminals.
fn photo(path: &Path) {
    write(path, Format::Jpeg, 2400, 1800, |x, y| {
        let grain = ((x.wrapping_mul(7_919) ^ y.wrapping_mul(104_729)).wrapping_mul(2_654_435_761) >> 29) as u8;
        let body = (600..1800).contains(&x) && (200..1600).contains(&y);
        let shade = (y / 18) as u8;
        if body && (300..420).contains(&y) && x % 200 < 110 {
            [70 + grain, 60 + grain, 40, 255]
        } else if body {
            [210 - shade + grain, 214 - shade + grain, 218 - shade, 255]
        } else {
            [90 + shade / 2 + grain, 100 + shade / 2, 96 + shade / 2, 255]
        }
    });
}

/// Lines of made-up small print in a frame.
fn nameplate(path: &Path) {
    write(path, Format::Png, 1000, 600, |x, y| {
        let edge = x < 12 || y < 12 || x >= 988 || y >= 588;
        let print = (60..900).contains(&x) && y > 60 && y < 540 && y % 80 > 50 && (x / 14) % 5 != 0;
        if edge || print { [20, 20, 20, 255] } else { [235, 235, 228, 255] }
    });
}

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(2);
    v
}

/// The demo open at Library ▸ Images, its file and the pictures in `dir`.
fn images_tab(dir: &Path, deltas: &Deltas) -> H {
    let path = crate::checks::ui::demo_file(dir);
    let mut h = harness(Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())));
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().choose_workspace(Workspace::Library);
    h.state_mut().shell.state.set_tab(Tab::Images);
    h.run_steps(4);
    h
}

fn click(h: &mut H, label: &str) {
    crate::common::get_by_key(h, label).click();
    h.run_steps(4);
}

fn type_path(h: &mut H, path: &Path) {
    h.get_by_id(PATH).focus();
    h.run_steps(2);
    h.get_by_id(PATH).type_text(&path.display().to_string());
    h.run_steps(3);
}

fn said(h: &H) -> String {
    let node = h.get_by_id(RESULT);
    let node = node.accesskit_node();
    node.label().or_else(|| node.value()).unwrap_or_default()
}

/// Wait until the previews are made, off the window's thread.
fn previews(h: &mut H) {
    for _ in 0..400 {
        h.run_steps(1);
        if h.state().shell.lib_images.is_ready() {
            h.run_steps(3);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the previews were not made");
}

#[test]
fn a_picture_is_added_replaced_found_and_removed_from_the_list() {
    let tmp = tempfile::Builder::new().prefix("ecad-images-").tempdir().unwrap();
    let mut h = images_tab(tmp.path(), &Deltas::default());
    let file = tmp.path().join("Works logo.png");
    logo(&file);
    type_path(&mut h, &file);
    h.get_by_id(KEEP).click();
    h.run_steps(2);
    click(&mut h, "Add image");
    let d = doc(&mut h);
    assert_eq!(d.images().len(), 1, "{}", said(&h));
    let (id, image) = d.images().iter().next().map(|(i, x)| (*i, x.clone())).unwrap();
    assert_eq!((image.name.as_str(), image.bytes), ("Works logo", std::fs::metadata(&file).unwrap().len()), "Keep original was ticked");
    assert!(said(&h).contains("Works logo"), "{}", said(&h));
    previews(&mut h);

    // The new image is picked: Replace is for it, and is no longer Keep original.
    nameplate(&file);
    type_path(&mut h, &file);
    click(&mut h, "Replace");
    let after = doc(&mut h).images()[&id].clone();
    assert!(after.px == [1000, 600] && after.name == image.name && after.hash != image.hash, "{after:?} {}", said(&h));

    // Used on a page: Go to shows it. Removed: what is said names the page, and one undo brings both back.
    run(&mut h, "placeimage", json!({"image": id.hex(), "page": d.page_order()[2].hex()}));
    h.run_steps(3);
    click(&mut h, "Go to");
    assert_eq!((h.state().shell.state.workspace, h.state().panel.active), (Workspace::Draw, Some(d.page_order()[2])));
    let back = |h: &mut H| {
        h.state_mut().choose_workspace(Workspace::Library);
        h.state_mut().shell.state.set_tab(Tab::Images);
        h.run_steps(3);
    };
    back(&mut h);

    // Used by a device: Go to shows its main symbol, not where it stands on the panel.
    let placed = *doc(&mut h).placed_images().keys().next().unwrap();
    let pages = |c| d.representations_of(ecad_model::Subject::Device(c)).map(|(_, r)| r.page).collect::<std::collections::BTreeSet<_>>();
    let main = |c| ecad_electrical::symbols::reps::goto_place(&d, c).map(|(page, _)| page);
    let on_panel = d.devices().keys().copied().find(|c| pages(*c).len() > 1 && main(*c).is_some()).unwrap();
    run(&mut h, "deleteplacedimage", json!({"placed": placed.hex()}));
    run(&mut h, "deviceimages", json!({"device": on_panel.hex(), "images": [id.hex()]}));
    click(&mut h, "Go to");
    assert_eq!(h.state().panel.active, main(on_panel));
    run(&mut h, "u", Value::Null);
    run(&mut h, "u", Value::Null);
    back(&mut h);
    click(&mut h, "Remove");
    let d = doc(&mut h);
    assert!(d.images().is_empty() && d.placed_images().is_empty());
    assert!(said(&h).contains("page"), "{}", said(&h));
    run(&mut h, "u", Value::Null);
    let d = doc(&mut h);
    assert_eq!((d.images().len(), d.placed_images().len()), (1, 1));
}

/// Look check: three images, one on a page, one on a device and one not used.
#[test]
fn look_check_library_images() {
    let Some(out) = shots() else { return };
    let tmp = tempfile::Builder::new().prefix("ecad-look-images-").tempdir().unwrap();
    ecad_app::canvas::register_sheet_faces();
    let deltas = Deltas::default();
    let mut h = images_tab(tmp.path(), &deltas);
    let add = |h: &mut H, name: &str, make: fn(&Path)| {
        let file = tmp.path().join(name);
        make(&file);
        run(h, "addimage", json!({"path": file}));
    };
    add(&mut h, "Logo.png", logo);
    add(&mut h, "Drive photo.jpg", photo);
    add(&mut h, "Nameplate.png", nameplate);
    let page = doc(&mut h).page_order()[2].hex();
    run(&mut h, "placeimage", json!({"image": "Logo", "page": page}));
    let device = doc(&mut h).devices().keys().next().unwrap().hex();
    run(&mut h, "deviceimages", json!({"device": device, "images": ["Drive photo"]}));
    previews(&mut h);
    // Its size: the name is a field, and what uses it is a link.
    let row = h.get_all_by_label_contains("Drive photo").find(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Row).unwrap().rect();
    crate::common::click(&mut h, eframe::egui::pos2(row.left() + 440.0, row.center().y));
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-library-images.png"));
}
