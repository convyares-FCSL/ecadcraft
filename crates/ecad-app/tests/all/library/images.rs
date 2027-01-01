//! Library ▸ Images on the demo project: a picture is added, renamed, replaced and removed from the list, which says
//! where each is used and goes there; and the look of the list (written only when `ECAD_TESTER_SHOTS` names a folder).

use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
use ecad_app::inspector::images;
use ecad_app::library::images::{KEEP, PATH, RESULT};
use ecad_app::shell::app::App;
use ecad_app::shell::{Tab, Workspace};
use ecad_canvas::geom::Vec2;
use ecad_model::{PageId, PlacedImage};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use std::path::Path;

use crate::common::{ById, Opts, harness, run};
use crate::pages::project_panel::{Deltas, doc, head, shot, shots};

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

/// The demo open at Library ▸ Images, its file and the pictures in `dir`. Its own pictures, the logos, are taken out of it first.
fn images_tab(dir: &Path, deltas: &Deltas) -> H {
    let path = crate::checks::ui::demo_file(dir);
    let mut h = harness(Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())));
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    for id in doc(&mut h).images().keys() {
        run(&mut h, "removeimage", json!({"image": id.hex()}));
    }
    assert_eq!((doc(&mut h).settings().logo, doc(&mut h).settings().logo_black), (None, None), "a picture that is gone is no logo");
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

/// The demo with the logo and the nameplate kept, and the page in the middle of the book shown in Draw.
fn with_pictures(dir: &Path, deltas: &Deltas) -> H {
    let mut h = images_tab(dir, deltas);
    for (name, make) in [("Logo.png", logo as fn(&Path)), ("Nameplate.png", nameplate)] {
        let file = dir.join(name);
        make(&file);
        run(&mut h, "addimage", json!({"path": file}));
    }
    h
}

fn draw(h: &mut H, page: PageId) {
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    h.state_mut().zoom_to_drawing();
    h.run_steps(3);
}

fn on_screen(h: &H, [x, y]: [f64; 2]) -> Pos2 {
    h.state().cad.canvas.xf.expect("the page is drawn").to_screen(Vec2::new(x, y))
}

fn click_at(h: &mut H, at: [f64; 2]) {
    let at = on_screen(h, at);
    crate::common::click(h, at);
}

fn drag_to(h: &mut H, from: [f64; 2], to: [f64; 2]) {
    let (from, to) = (on_screen(h, from), on_screen(h, to));
    crate::common::drag(h, from, to);
}

fn only_placed(h: &mut H) -> PlacedImage {
    let d = doc(h);
    assert_eq!(d.placed_images().len(), 1);
    d.placed_images().values().next().unwrap().clone()
}

fn keys(h: &mut H, modifiers: Modifiers, key: Key) {
    h.key_press_modifiers(modifiers, key);
    h.run_steps(3);
}

/// The page the pictures go on, and a wide empty place on it.
fn free_place(h: &mut H) -> (PageId, [f64; 2]) {
    (doc(h).page_order()[2], [150.0, 190.0])
}

#[test]
fn a_picture_is_put_down_by_a_click_then_sized_by_its_corner_and_moved_by_its_middle() {
    let tmp = tempfile::Builder::new().prefix("ecad-place-image-").tempdir().unwrap();
    let mut h = with_pictures(tmp.path(), &Deltas::default());
    let (page, at) = free_place(&mut h);
    draw(&mut h, page);
    h.state_mut().choose_workspace(Workspace::Library);
    h.state_mut().shell.state.set_tab(Tab::Images);
    h.run_steps(3);
    let plate = *doc(&mut h).images().iter().find(|(_, i)| i.name == "Nameplate").unwrap().0;
    h.state_mut().shell.lib_images.table.selection.set([plate]);
    h.run_steps(2);
    let before = head(&mut h);
    click(&mut h, "Place");
    assert_eq!(h.state().shell.state.workspace, Workspace::Draw);
    assert_eq!(head(&mut h), before, "nothing is placed until the click");
    let spot = on_screen(&h, at);
    crate::common::click(&mut h, spot);
    let put = only_placed(&mut h);
    assert!(h.state().cad.session.running.is_none(), "one click puts it down and ends");
    assert!(put.image == plate && put.page == page && (put.at.x - at[0]).hypot(put.at.y - at[1]) < 3.0, "{put:?}");

    // Picked by a click inside it: its corner makes it larger and keeps its shape, its middle moves it.
    let [w, t] = put.size;
    click_at(&mut h, [put.at.x + w * 0.3, put.at.y - t * 0.2]);
    assert_eq!(h.state().cad.session.selection().len(), 1, "picked");
    let corner = [put.at.x + w / 2.0, put.at.y - t / 2.0];
    drag_to(&mut h, corner, [corner[0] + 30.0, corner[1] - 5.0]);
    let sized = only_placed(&mut h);
    assert!(sized.size[0] > w + 10.0 && (sized.size[0] / sized.size[1] - w / t).abs() < 0.02, "{sized:?}");
    assert_eq!(head(&mut h), before + 2, "one step for the place and one for the size");
    // Shift lets it stretch; Esc while it is dragged leaves it as it was.
    let corner = [sized.at.x - sized.size[0] / 2.0, sized.at.y - sized.size[1] / 2.0];
    let (from, to) = (on_screen(&h, corner), on_screen(&h, [corner[0] + 40.0, corner[1]]));
    crate::common::drag_with(&mut h, from, to, Modifiers::SHIFT);
    let stretched = only_placed(&mut h);
    assert!((stretched.size[0] / stretched.size[1] - w / t).abs() > 0.2, "{stretched:?}");
    keys(&mut h, Modifiers::COMMAND, Key::Z);
    let button = |h: &mut H, pos: Pos2, pressed: bool| {
        h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    };
    crate::common::pointer_to(&mut h, from);
    button(&mut h, from, true);
    crate::common::pointer_to(&mut h, to);
    keys(&mut h, Modifiers::NONE, Key::Escape);
    button(&mut h, to, false);
    assert!(only_placed(&mut h) == sized && h.state().cad.session.running.is_none());
    click_at(&mut h, [put.at.x + w * 0.3, put.at.y - t * 0.2]);
    let still = head(&mut h);
    drag_to(&mut h, [sized.at.x, sized.at.y], [sized.at.x + 40.0, sized.at.y + 20.0]);
    let moved = only_placed(&mut h);
    assert!(moved.size == sized.size && (moved.at.x - sized.at.x - 40.0).abs() < 3.0, "{moved:?}");
    assert_eq!(head(&mut h), still + 1);
    keys(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(only_placed(&mut h), sized, "one undo puts the move back");
    keys(&mut h, Modifiers::NONE, Key::Escape);
    click_at(&mut h, [sized.at.x + 20.0, sized.at.y - 10.0]);
    keys(&mut h, Modifiers::NONE, Key::Delete);
    assert!(doc(&mut h).placed_images().is_empty());
}

#[test]
fn a_symbol_on_a_picture_is_picked_before_it() {
    let tmp = tempfile::Builder::new().prefix("ecad-under-image-").tempdir().unwrap();
    let mut h = with_pictures(tmp.path(), &Deltas::default());
    let (page, at) = free_place(&mut h);
    draw(&mut h, page);
    run(&mut h, "place", json!({"symbol": "coil", "at": at}));
    run(&mut h, "placeimage", json!({"image": "Nameplate", "page": page.hex(), "at": at, "width": 90.0}));
    h.state_mut().open_inspector();
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
    // Inside the coil, off its lines.
    let inside = on_screen(&h, [at[0] + 1.0, at[1] + 1.0]);
    crate::common::click(&mut h, inside);
    assert!(h.query_by_id(images::WIDTH).is_none(), "the coil is picked, not the picture under it");
    assert_eq!(h.state().cad.session.selection().len(), 1);
    click_at(&mut h, [at[0] - 35.0, at[1] + 15.0]);
    h.get_by_id(images::WIDTH);
}

#[test]
fn the_panel_shows_the_picked_picture_and_its_size_is_typed_there() {
    let tmp = tempfile::Builder::new().prefix("ecad-image-card-").tempdir().unwrap();
    let mut h = with_pictures(tmp.path(), &Deltas::default());
    let (page, at) = free_place(&mut h);
    draw(&mut h, page);
    run(&mut h, "placeimage", json!({"image": "Nameplate", "at": at, "width": 80.0}));
    h.state_mut().open_inspector();
    let put = only_placed(&mut h);
    click_at(&mut h, [at[0] + 20.0, at[1] + 10.0]);
    let typed = |h: &mut H, id: &str, text: &str| {
        h.get_by_id(id).focus();
        h.run_steps(2);
        keys(h, Modifiers::COMMAND, Key::A);
        h.get_by_id(id).type_text(text);
        h.run_steps(2);
        keys(h, Modifiers::NONE, Key::Enter);
        h.run_steps(3);
    };
    typed(&mut h, images::WIDTH, "40,5");
    let now = only_placed(&mut h);
    assert!((now.size[0] - 40.5).abs() < 1e-9 && now.at == put.at, "{now:?}");
    typed(&mut h, images::HEIGHT, "wide");
    assert_eq!(only_placed(&mut h), now, "a word is no size");
    h.get_by_id(images::ERROR);
    h.get_by_id(images::IN_LIBRARY).click();
    h.run_steps(4);
    assert_eq!((h.state().shell.state.workspace, h.state().shell.state.tab()), (Workspace::Library, Tab::Images));
    assert!(h.state().shell.lib_images.table.selection.contains(put.image));
    assert_eq!(ecad_app::inspector::shows_word(h.state_mut()), "Image");
}

#[test]
fn a_device_gets_a_picture_in_its_panel_and_loses_it_again() {
    let tmp = tempfile::Builder::new().prefix("ecad-device-image-").tempdir().unwrap();
    let mut h = with_pictures(tmp.path(), &Deltas::default());
    let d = doc(&mut h);
    let device = *d.devices().keys().find(|c| ecad_electrical::symbols::reps::goto_place(&d, **c).is_some()).unwrap();
    let symbol = ecad_electrical::symbols::reps::goto_place(&d, device).unwrap().0;
    let symbol = d.representations_of(ecad_model::Subject::Device(device)).find(|(_, r)| r.page == symbol).unwrap().0;
    let plate = *d.images().iter().find(|(_, i)| i.name == "Nameplate").unwrap().0;
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().goto_symbol(symbol).unwrap();
    h.state_mut().open_inspector();
    h.run_steps(5);
    let press = |h: &mut H, id: &str| {
        h.get_by_id(id).scroll_to_me();
        h.run_steps(20);
        h.get_by_id(id).click();
        h.run_steps(4);
    };
    crate::inspector::device_sections_on_the_demo::add(&mut h, images::SECTION);
    press(&mut h, images::ADD);
    crate::common::get_by_key(&h, "Nameplate").click();
    h.run_steps(4);
    assert_eq!(doc(&mut h).devices()[&device].images, [plate]);
    previews_of_panel(&mut h);
    press(&mut h, &format!("{}.0", images::REMOVE));
    assert!(doc(&mut h).devices()[&device].images.is_empty());
}

#[test]
fn clean_up_says_why_nothing_was_freed_and_a_page_at_rest_reads_no_picture() {
    let tmp = tempfile::Builder::new().prefix("ecad-image-rest-").tempdir().unwrap();
    let mut h = images_tab(tmp.path(), &Deltas::default());
    // Pictures of its own: another test in the same process may read the ones they share.
    for (name, shade) in [("Logo", 31), ("Nameplate", 32)] {
        let file = tmp.path().join(format!("{name}.png"));
        write(&file, Format::Png, 600, 240, |x, _| [shade, (x / 4) as u8, 170, 255]);
        run(&mut h, "addimage", json!({"path": file}));
    }
    let keys: Vec<[u8; 32]> = doc(&mut h).images().values().filter(|i| ["Logo", "Nameplate"].contains(&i.name.as_str())).map(|i| i.hash.0).collect();
    assert_eq!(keys.len(), 2);
    let reads = || keys.iter().map(ecad_canvas::pictures::reads).sum::<usize>();
    click(&mut h, "Clean up");
    assert!(said(&h).contains("History can still show it"), "{}", said(&h));
    let (page, at) = free_place(&mut h);
    run(&mut h, "placeimage", json!({"image": "Logo", "page": page.hex(), "at": at}));
    draw(&mut h, page);
    let mut last = 0;
    for _ in 0..200 {
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
        last = reads();
    }
    assert!(last > 0, "the picture on the page was read");
    h.run_steps(60);
    assert_eq!(reads(), last, "sixty more frames read nothing");
}

/// Wait until the panel's picture is read.
fn previews_of_panel(h: &mut H) {
    for _ in 0..200 {
        h.run_steps(1);
        if h.query_all_by_role(eframe::egui::accesskit::Role::Image).any(|n| n.accesskit_node().label().as_deref() == Some("Nameplate")) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    panic!("the panel showed no picture");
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

/// The project's logo is chosen in Settings; a title block takes a picture file as a logo of its own; the list says so
/// of both.
#[test]
fn a_picture_becomes_the_projects_logo_and_a_title_blocks_own() {
    use ecad_app::title_blocks::{self, inspector};
    use ecad_model::objects::title_block::BlockItem;
    let tmp = tempfile::Builder::new().prefix("ecad-logo-").tempdir().unwrap();
    let deltas = Deltas::default();
    let mut h = images_tab(tmp.path(), &deltas);
    let file = tmp.path().join("Works logo.png");
    logo(&file);
    run(&mut h, "addimage", json!({"path": file}));
    h.state_mut().open_settings(ecad_app::settings::Section::Project);
    h.run_steps(4);
    click(&mut h, "ecad.project.logo");
    h.get_by_label("Works logo").click();
    h.run_steps(4);
    let works = doc(&mut h).settings().logo.expect("set at once");
    // The one for Black is under it, and the company's two are there once the project has a company's standard.
    assert!(h.query_by_id("ecad.project.logo.company").is_none());
    click(&mut h, "ecad.project.logo.black");
    h.get_all_by_label("Works logo").last().unwrap().click();
    h.run_steps(4);
    run(&mut h, "standard", json!({"new": "Northfield"}));
    h.run_steps(4);
    click(&mut h, "ecad.project.logo.company");
    h.get_all_by_label("Works logo").last().unwrap().click();
    h.run_steps(4);
    let d = doc(&mut h);
    assert_eq!((d.settings().logo_black, d.company().unwrap().logo, d.company().unwrap().logo_black), (Some(works), Some(works), None));
    if let Some(out) = shots() {
        let _ = shot(&h, &deltas, &out.join("logo-settings.png"));
        let was = h.state().shell.state.theme;
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::LIGHT);
        h.run_steps(4);
        let _ = shot(&h, &deltas, &out.join("logo-settings-light.png"));
        h.state_mut().shell.state.theme = was;
        h.run_steps(4);
    }

    h.state_mut().close_settings();
    h.run_steps(2);

    // A second one, into the logo box of a title block of the project's own.
    let customer = tmp.path().join("Customer.png");
    write(&customer, Format::Png, 200, 200, |x, _| if x < 100 { [180, 40, 40, 255] } else { [40, 40, 40, 255] });
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, title_blocks::head::COPY);
    let is_logo = |i: &BlockItem| matches!(i, BlockItem::Logo { .. });
    let draft = |h: &H| h.state().library.tb.draft.as_ref().unwrap().now.layout.items.clone();
    let at = draft(&h).iter().position(is_logo).unwrap();
    h.state_mut().library.tb.draft.as_mut().unwrap().selected = [at].into();
    let whole = ecad_model::objects::title_block::Rect { x: 1.0, y: 1.0, w: 30.0, h: 15.0 };
    h.state_mut().library.tb.dxf =
        Some(title_blocks::DxfAsk { path: customer.display().to_string(), logo_at: Some(whole), ..title_blocks::DxfAsk::default() });
    h.run_steps(3);
    click(&mut h, "library.tb.logo.go");
    assert!(h.state().library.tb.dxf.is_none(), "{:?}", h.state().library.tb.dxf);
    let items = draft(&h);
    let BlockItem::Logo { image: Some(own), .. } = &items[at] else { panic!("{:?}", items[at]) };
    assert_eq!(items.iter().filter(|i| is_logo(i)).count(), 1, "in the picked box");
    assert_ne!(*own, works);
    if let Some(out) = shots() {
        for _ in 0..60 {
            h.run_steps(1);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = shot(&h, &deltas, &out.join("logo-title-block.png"));
    }
    h.state_mut().library.tb.draft.as_mut().unwrap().selected.clear();
    h.run_steps(3);
    click(&mut h, inspector::SAVE);
    let d = doc(&mut h);
    assert_eq!(ecad_electrical::images::title_blocks_with(&d, *own).len(), 1, "{:?}", h.state().library.tb.notice);

    h.state_mut().choose_workspace(Workspace::Library);
    h.state_mut().shell.state.set_tab(Tab::Images);
    h.run_steps(4);
    let row = h.get_all_by_label_contains("Works logo").find(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Row).unwrap();
    assert!(row.accesskit_node().label().unwrap_or_default().contains("Project logo"), "{:?}", row.accesskit_node().label());
    if let Some(out) = shots() {
        run(&mut h, "newpage", json!({"generated": "cover", "title": "Cover"}));
        run(&mut h, "printbook", json!({"path": out.join("logo.pdf"), "colour": "colour"}));
    }
}

/// Look check: a page with a logo and a photo among wires, the photo picked; and a device with its nameplate.
#[test]
fn look_check_images_on_a_page() {
    let Some(out) = shots() else { return };
    let tmp = tempfile::Builder::new().prefix("ecad-look-placed-").tempdir().unwrap();
    ecad_app::canvas::register_sheet_faces();
    let deltas = Deltas::default();
    let mut h = with_pictures(tmp.path(), &deltas);
    let file = tmp.path().join("Drive photo.jpg");
    photo(&file);
    run(&mut h, "addimage", json!({"path": file}));
    let (page, _) = free_place(&mut h);
    draw(&mut h, page);
    run(&mut h, "placeimage", json!({"image": "Logo", "at": [100, 135], "width": 60.0}));
    run(&mut h, "placeimage", json!({"image": "Drive photo", "at": [138, 200], "width": 80.0}));
    let d = doc(&mut h);
    let device = *d.devices().keys().find(|c| ecad_electrical::symbols::reps::goto_place(&d, **c).is_some_and(|(on, _)| on == page)).unwrap();
    run(&mut h, "deviceimages", json!({"device": device.hex(), "images": ["Nameplate"]}));
    h.state_mut().open_inspector();
    let wait = |h: &mut H| {
        for _ in 0..60 {
            h.run_steps(1);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    click_at(&mut h, [165.0, 180.0]);
    wait(&mut h);
    let _ = shot(&h, &deltas, &out.join("look-images-picked.png"));
    run(&mut h, "printbook", json!({"path": out.join("look-images.pdf"), "colour": "colour", "scope": {"pages": "3"}}));
    let d = doc(&mut h);
    let symbol = d.representations_of(ecad_model::Subject::Device(device)).find(|(_, r)| r.page == page).unwrap().0;
    h.state_mut().goto_symbol(symbol).unwrap();
    h.run_steps(5);
    h.get_by_id(&format!("{}.0", images::REMOVE)).scroll_to_me();
    wait(&mut h);
    let _ = shot(&h, &deltas, &out.join("look-images-device.png"));
}
