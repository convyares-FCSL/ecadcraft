//! Adding, replacing, removing and cleaning up images in a project on disk: one copy of a picture, nothing read on
//! opening, no picture taken away that undo, History, another branch or an issued revision can show, and a picture
//! whose bytes are missing or damaged.

use ecad_electrical::checks::images::Lost;
use ecad_model::objects::underlay::AssetHash;
use ecad_model::{DeviceId, ImageId, PlacedImageId};
use serde_json::{Value, json};

use super::pictures::*;
use crate::common::{H, close_all, id, reopen};
use crate::history::branches_and_versions::{TempDir, raw, saved, verify};

/// Adds the picture `bytes` as a file called `name`.
pub(super) fn add(h: &mut H, d: &TempDir, name: &str, bytes: &[u8]) -> Value {
    let file = d.path(name);
    std::fs::write(&file, bytes).unwrap();
    let v = h.run("addimage", json!({"path": file})).unwrap();
    std::fs::remove_file(&file).unwrap();
    v
}

pub(crate) fn close(mut h: H) {
    close_all(&mut h.s);
}

/// The hashes and stored sizes of the file's `assets` table, read past the program.
pub(crate) fn assets(path: &str) -> Vec<(AssetHash, usize)> {
    let mut out = Vec::new();
    let store = ecad_file::Store::open(std::path::Path::new(path), false).unwrap();
    store
        .reader()
        .unwrap()
        .raw_rows(|table, key, value| {
            if table == "assets" {
                out.push((AssetHash(key.try_into().unwrap()), value.len()));
            }
            Ok(())
        })
        .unwrap();
    out
}

fn hash_of(h: &mut H, image: ImageId) -> AssetHash {
    h.doc().images()[&image].hash
}

fn shown_bytes(h: &mut H, hash: &AssetHash) -> Result<std::sync::Arc<[u8]>, Lost> {
    h.project.picture(&mut h.s, hash).unwrap()
}

fn image_checks(h: &mut H) -> Vec<String> {
    let v = h.run("checks", json!({})).unwrap();
    let rows = v["checks"].as_array().unwrap_or_else(|| panic!("{v}"));
    rows.iter().filter(|r| r["kind"] == json!("image-lost")).map(|r| r["which"].as_str().unwrap_or_default().to_string()).collect()
}

#[test]
fn an_image_is_in_the_file_at_once_and_undo_and_redo_need_no_source_file() {
    let d = TempDir::new("image-add");
    let (mut h, path) = saved(&d, 5001);
    let v = add(&mut h, &d, "Pump photo.jpg", &with_camera_data(&photo_jpeg(2600, 1300), 1));
    let image: ImageId = id(&v, "image");
    assert_eq!((v["name"].as_str(), v["px"].clone()), (Some("Pump photo"), json!([2000, 1000])), "{v}");
    assert_eq!(v["before"]["px"], json!([2600, 1300]), "{v}");
    assert!(h.p(|p| p.ledger.persisted() == p.ledger.head()), "written at once: the journal holds no bytes");
    let hash = hash_of(&mut h, image);
    let shown = shown_bytes(&mut h, &hash).unwrap();
    h.run("u", Value::Null).unwrap();
    assert!(h.doc().images().is_empty());
    h.run("redo", Value::Null).unwrap();
    assert!(h.doc().images().contains_key(&image));
    close(h);
    verify(&path);
    let mut h = reopen(&path, 7);
    assert_eq!(shown_bytes(&mut h, &hash).unwrap(), shown);
    assert_eq!(h.doc().images()[&image].bytes, shown.len() as u64);
    close(h);
}

#[test]
fn the_same_picture_twice_is_two_images_and_one_copy() {
    let d = TempDir::new("image-twice");
    let (mut h, path) = saved(&d, 5002);
    let picture = logo(300, 120);
    let a: ImageId = id(&add(&mut h, &d, "Logo.png", &picture), "image");
    let v = add(&mut h, &d, "Logo.png", &picture);
    let b: ImageId = id(&v, "image");
    assert_eq!(v["name"], json!("Logo 2"), "no two images have one name");
    assert!(v["message"].as_str().unwrap().contains("kept once"), "{v}");
    assert!(a != b && hash_of(&mut h, a) == hash_of(&mut h, b));
    // The size the image list shows is the one in the file: a PNG is stored as it is, after its flag and media type.
    let listed = h.doc().images()[&a].bytes;
    close(h);
    let stored = assets(&path);
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].1 as u64, listed + 2 + "image/png".len() as u64);
}

#[test]
fn an_agent_adds_a_picture_as_data_and_a_wrong_call_changes_nothing() {
    let d = TempDir::new("image-data");
    let (mut h, _) = saved(&d, 5003);
    let data = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let head = h.head();
    for (params, said) in [
        (json!({}), "Give the picture"),
        (json!({"data": data, "path": "a.png"}), "not both"),
        (json!({"data": "%%"}), "not base64"),
        (json!({"data": "R0lGODlh"}), "PNG or JPEG"),
        (json!({"path": d.path("none.png")}), "Cannot read"),
        (json!({"data": data, "name": " "}), "name"),
    ] {
        let e = h.run("addimage", params.clone()).unwrap_err();
        assert!(e.contains(said), "{params}: {e}");
    }
    assert_eq!(h.head(), head);
    let v = h.run("addimage", json!({"data": data, "name": "Dot"})).unwrap();
    assert_eq!((v["name"].clone(), v["media"].clone(), v["px"].clone()), (json!("Dot"), json!("image/png"), json!([1, 1])));
}

/// Opening asks whether the pictures are there and reads none; a save of another change writes no picture again.
#[test]
fn opening_reads_no_picture_and_another_change_does_not_write_it_again() {
    let d = TempDir::new("image-lazy");
    let (mut h, path) = saved(&d, 5004);
    let image: ImageId = id(&add(&mut h, &d, "Photo.jpg", &photo_jpeg(1800, 1200)), "image");
    let hash = hash_of(&mut h, image);
    close(h);
    let mut h = reopen(&path, 8);
    assert!(h.p(|p| p.ledger.kept_asset(&hash).is_none()), "opening kept no bytes");
    h.run("wire", json!({"points": [[200, 10], [260, 10]]})).unwrap();
    h.write().unwrap();
    assert!(h.p(|p| p.ledger.kept_asset(&hash).is_none()), "and saving another change read none");
    assert!(shown_bytes(&mut h, &hash).is_ok(), "it is read when it is asked for");
    close(h);
    verify(&path);
}

#[test]
fn a_replaced_picture_changes_where_it_is_used_and_keeps_its_name_and_width() {
    let d = TempDir::new("image-replace");
    let (mut h, _) = saved(&d, 5005);
    let image: ImageId = id(&add(&mut h, &d, "Logo.png", &logo(300, 100)), "image");
    let placed: PlacedImageId = id(&h.run("placeimage", json!({"image": "Logo", "width": 60})).unwrap(), "placed");
    assert_eq!(h.doc().placed_images()[&placed].size, [60.0, 20.0], "it keeps the picture's shape");
    let file = d.path("new.png");
    std::fs::write(&file, logo(300, 150)).unwrap();
    let v = h.run("replaceimage", json!({"image": "logo", "path": file})).unwrap();
    assert_eq!((v["changed"].clone(), v["name"].clone()), (json!(true), json!("Logo")));
    let doc = h.doc();
    assert_eq!((doc.images()[&image].px, doc.placed_images()[&placed].size), ([300, 150], [60.0, 30.0]));
    let head = h.head();
    assert_eq!(h.run("replaceimage", json!({"image": "Logo", "path": file})).unwrap()["changed"], json!(false));
    assert_eq!(h.head(), head, "the same picture is no step");
    h.run("u", Value::Null).unwrap();
    assert_eq!(h.doc().placed_images()[&placed].size, [60.0, 20.0]);
    h.check();
}

#[test]
fn removing_a_used_image_says_where_it_was_and_one_undo_brings_it_all_back() {
    let d = TempDir::new("image-remove");
    let (mut h, _) = saved(&d, 5006);
    let device: DeviceId = id(&h.run("place", json!({"symbol": "no", "at": [900, 0], "tag": "-K77"})).unwrap(), "device");
    add(&mut h, &d, "Nameplate.png", &line_art(400, 200));
    h.run("placeimage", json!({"image": "Nameplate", "at": [100, 100]})).unwrap();
    h.run("deviceimages", json!({"device": device.hex(), "images": ["Nameplate"]})).unwrap();
    let before = h.doc();
    let v = h.run("removeimage", json!({"image": "Nameplate"})).unwrap();
    let message = v["message"].as_str().unwrap();
    assert!(message.contains("page 1") && message.contains("-K77"), "{message}");
    let doc = h.doc();
    assert!(doc.images().is_empty() && doc.placed_images().is_empty() && doc.devices()[&device].images.is_empty());
    h.run("u", Value::Null).unwrap();
    let after = h.doc();
    assert_eq!((after.images(), after.placed_images(), after.devices()), (before.images(), before.placed_images(), before.devices()));
    h.check();
}

/// A deleted page takes its placed images with it, and the image stays.
#[test]
fn a_page_with_an_image_can_be_deleted_and_comes_back_whole() {
    let d = TempDir::new("image-page");
    let (mut h, _) = saved(&d, 5007);
    let page = h.run("newpage", json!({"title": "Photos"})).unwrap()["page"].clone();
    add(&mut h, &d, "Logo.png", &logo(300, 100));
    h.run("placeimage", json!({"image": "Logo", "page": page})).unwrap();
    h.run("deletepage", json!({"page": page})).unwrap();
    assert!(h.doc().placed_images().is_empty() && h.doc().images().len() == 1);
    h.run("u", Value::Null).unwrap();
    assert_eq!(h.doc().placed_images().len(), 1);
    h.check();
}

/// A picture is needed while undo, History, another branch or an issued revision can show it, and a clean-up takes
/// none of those; one that nothing names goes.
#[test]
fn a_clean_up_takes_only_what_nothing_can_show_any_more() {
    let d = TempDir::new("image-clean");
    let (mut h, path) = saved(&d, 5008);
    // Undone; replaced and removed, so only History has them; on another branch only; in an issued revision only.
    let undone: ImageId = id(&add(&mut h, &d, "Undone.png", &logo(100, 40)), "image");
    let undone = hash_of(&mut h, undone);
    h.run("u", Value::Null).unwrap();
    let old: ImageId = id(&add(&mut h, &d, "Old.png", &logo(100, 41)), "image");
    let first = hash_of(&mut h, old);
    let file = d.path("other.png");
    std::fs::write(&file, logo(100, 42)).unwrap();
    h.run("replaceimage", json!({"image": "Old", "path": file})).unwrap();
    let second = hash_of(&mut h, old);
    h.run("removeimage", json!({"image": "Old"})).unwrap();
    let issued: ImageId = id(&add(&mut h, &d, "Issued.png", &logo(100, 43)), "image");
    let issued = hash_of(&mut h, issued);
    h.run("projectprops", json!({"title": "Pump", "rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    raw(&mut h, "issuerevision", json!({"date": "2026-11-01"})).unwrap();
    h.run("removeimage", json!({"image": "Issued"})).unwrap();
    raw(&mut h, "branch", json!({"name": "X"})).unwrap();
    let branch: ImageId = id(&raw(&mut h, "addimage", json!({"data": base64(&logo(100, 44)), "name": "Branch"})).unwrap(), "image");
    let branch = hash_of(&mut h, branch);
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    close(h);

    // Bytes that no step names, as a step lost with its journal leaves.
    let orphan = logo(100, 45);
    let store = ecad_file::Store::open(std::path::Path::new(&path), true).unwrap();
    let mut w = store.writer().unwrap();
    let (orphan, _) = w.put_asset("image/png", &orphan).unwrap();
    // And a file that is stored packed.
    let drawing = b"0\nLINE\n8\nVISIBLE\n".repeat(2_000);
    let (packed, _) = w.put_asset(ecad_model::objects::underlay::DXF_MEDIA, &drawing).unwrap();
    w.commit().unwrap();
    drop(store);
    let stored = assets(&path);
    assert_eq!(stored.len(), 7);
    let size = |hash| stored.iter().find(|(h, _)| h.0 == hash).unwrap().1;
    assert!(size(packed) < drawing.len() / 10);

    let mut h = reopen(&path, 9);
    let v = raw(&mut h, "cleanupimages", json!({})).unwrap();
    assert_eq!((v["removed"].clone(), v["left"].clone()), (json!(2), json!(5)), "{v}");
    assert_eq!(v["freed"], json!(size(orphan) + size(packed)), "what they took in the file: {v}");
    let v = raw(&mut h, "cleanupimages", json!({})).unwrap();
    assert_eq!(v["removed"], json!(0), "{v}");
    for hash in [undone, first, second, issued, branch] {
        assert!(shown_bytes(&mut h, &hash).is_ok(), "{}", hash.hex());
    }
    close(h);
    verify(&path);
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        out.extend((0..4).map(|i| if i <= c.len() { char::from(LETTERS[(n >> (18 - 6 * i) & 63) as usize]) } else { '=' }));
    }
    out
}

/// The bytes are gone, or are not the ones kept: the project opens and works, Checks names the image, and the same
/// picture put back makes it whole.
#[test]
fn a_missing_or_damaged_picture_is_named_in_checks_and_replace_puts_it_back() {
    for (seed, damaged) in [(5009, false), (5010, true)] {
        let d = TempDir::new(if damaged { "image-damaged" } else { "image-missing" });
        let (mut h, path) = saved(&d, seed);
        let picture = logo(300, 120);
        let image: ImageId = id(&add(&mut h, &d, "Logo.png", &picture), "image");
        h.run("placeimage", json!({"image": "Logo", "at": [100, 100]})).unwrap();
        h.write().unwrap();
        let hash = hash_of(&mut h, image);
        assert_eq!(image_checks(&mut h), Vec::<String>::new());
        close(h);
        break_asset(&path, &hash, damaged);

        let mut h = reopen(&path, 10);
        // The page shown on opening has the picture on it, so its damage is found at once.
        let rows = image_checks(&mut h);
        assert!(shown_bytes(&mut h, &hash).is_err());
        let word = if damaged { "damaged" } else { "missing" };
        assert!(rows.len() == 1 && rows[0].contains("Logo") && rows[0].contains(word), "{rows:?}");
        // Nothing else stops: an edit, a save, a report and an export.
        h.run("wire", json!({"points": [[200, 10], [260, 10]]})).unwrap();
        h.write().unwrap();
        h.run("printbook", json!({})).unwrap();

        let file = d.path("again.png");
        std::fs::write(&file, &picture).unwrap();
        let v = h.run("replaceimage", json!({"image": "Logo", "path": file})).unwrap();
        assert_eq!(v["changed"], json!(false), "it is the picture it had: {v}");
        assert_eq!(image_checks(&mut h), Vec::<String>::new());
        close(h);
        let mut h = reopen(&path, 11);
        assert!(shown_bytes(&mut h, &hash).is_ok(), "the file has it again");
        close(h);
        verify(&path);
    }
}

/// Two projects with the same picture, one of them open: the other's lost copy is a frame and is named in Checks, and
/// the sound one still shows.
#[test]
fn a_lost_picture_is_lost_while_another_open_project_shows_the_same_one() {
    for (seed, damaged) in [(5013, false), (5015, true)] {
        let (d, d2) = (TempDir::new("image-sound"), TempDir::new("image-lost"));
        let project = |d: &TempDir, seed| {
            let (mut h, path) = saved(d, seed);
            add(&mut h, d, "Logo.png", &logo(310, 124));
            h.run("placeimage", json!({"image": "Logo", "at": [100, 100]})).unwrap();
            h.write().unwrap();
            (h, path)
        };
        let (mut sound, _) = project(&d, seed);
        let (mut other, path) = project(&d2, seed + 1);
        let hash = other.doc().images().values().next().unwrap().hash;
        close(other);
        break_asset(&path, &hash, damaged);

        let mut lost = reopen(&path, 14);
        assert_eq!(image_checks(&mut lost).len(), 1, "damaged: {damaged}");
        assert!(!has_its_file(&mut lost));
        assert_eq!(image_checks(&mut sound), Vec::<String>::new());
        assert!(has_its_file(&mut sound));
        close(lost);
        close(sound);
    }
}

/// Whether the one picture on the page shown, and on a drawing of it made afresh, has its file.
fn has_its_file(h: &mut H) -> bool {
    use ecad_canvas::doc::{Drawing, EntityKind};
    let of = |d: &Drawing| d.model.iter().find_map(|e| if let EntityKind::Picture(p) = &e.kind { Some(p.source.bytes.is_some()) } else { None });
    let shown = of(h.s.doc().unwrap()).unwrap();
    let page = h.first_page();
    assert_eq!(h.p(|p| of(&ecad_engine::pages::preview::preview_drawing(p, page).unwrap())), Some(shown));
    shown
}

/// Take the bytes of `hash` out of the file, or change one of them.
pub(crate) fn break_asset(path: &str, hash: &AssetHash, damaged: bool) {
    use redb::ReadableTable as _;
    let table = redb::TableDefinition::<[u8; 32], &[u8]>::new("assets");
    let db = redb::Database::open(path).unwrap();
    let w = db.begin_write().unwrap();
    {
        let mut t = w.open_table(table).unwrap();
        let mut value = t.get(hash.0).unwrap().unwrap().value().to_vec();
        if damaged {
            let last = value.len() - 20;
            value[last] ^= 0xff;
            t.insert(hash.0, value.as_slice()).unwrap();
        } else {
            t.remove(hash.0).unwrap();
        }
    }
    w.commit().unwrap();
}

/// A page of the file that holds only part of a picture is damaged: the project opens and takes changes, and the same
/// picture put back mends it.
#[test]
fn a_damaged_page_inside_a_picture_stops_nobody_working() {
    const PAGE: usize = 4096;
    let d = TempDir::new("image-pages");
    let (mut h, path) = saved(&d, 5012);
    let picture = photo_jpeg(1600, 900);
    let image: ImageId = id(&add(&mut h, &d, "Photo.jpg", &picture), "image");
    let hash = hash_of(&mut h, image);
    let kept = shown_bytes(&mut h, &hash).unwrap();
    close(h);
    let mut file = std::fs::read(&path).unwrap();
    let inside = &kept[2 * PAGE..2 * PAGE + 64];
    let hits: Vec<usize> = (0..file.len() - 64).filter(|at| file[*at..].starts_with(inside)).collect();
    assert!(!hits.is_empty());
    for at in hits {
        file[at / PAGE * PAGE..][..PAGE].fill(0);
    }
    std::fs::write(&path, &file).unwrap();

    let mut h = reopen(&path, 12);
    assert!(h.p(|p| p.file_status().read_only.is_none()));
    assert!(shown_bytes(&mut h, &hash).is_err());
    assert_eq!(image_checks(&mut h).len(), 1);
    h.run("wire", json!({"points": [[200, 10], [260, 10]]})).unwrap();
    h.write().unwrap();
    let again = d.path("again.jpg");
    std::fs::write(&again, &picture).unwrap();
    h.run("replaceimage", json!({"image": "Photo", "path": again})).unwrap();
    assert_eq!(image_checks(&mut h), Vec::<String>::new());
    close(h);
    let mut h = reopen(&path, 13);
    assert!(shown_bytes(&mut h, &hash).is_ok());
    close(h);
    verify(&path);
}

/// The project file with the first page of the picture `hash` damaged: where its key is, and so its place in the file.
fn without_first_page(path: &str, hash: &AssetHash) -> Vec<u8> {
    const PAGE: usize = 4096;
    let mut file = std::fs::read(path).unwrap();
    let hits: Vec<usize> = (0..file.len() - 32).filter(|at| at % PAGE < 64 && file[*at..].starts_with(&hash.0)).collect();
    assert!(!hits.is_empty());
    for at in hits {
        file[at / PAGE * PAGE..][..PAGE].fill(0);
    }
    file
}

/// A place that is damaged after the project was opened, a step in the middle of another branch, is met when that branch is
/// shown: the project is read-only from then on, with the damage as the reason, and Save As keeps what is shown, what was
/// drawn since and the picture.
#[test]
fn a_page_found_damaged_while_the_project_is_open_makes_it_read_only() {
    const PAGE: usize = 4096;
    let d = TempDir::new("image-later");
    let (mut h, path) = saved(&d, 5014);
    let image: ImageId = id(&add(&mut h, &d, "Logo.png", &logo(300, 120)), "image");
    let kept = hash_of(&mut h, image);
    raw(&mut h, "branch", json!({"name": "Long"})).unwrap();
    for i in 0..80 {
        raw(&mut h, "wire", json!({"points": [[200, 10 + i], [260, 10 + i]]})).unwrap();
    }
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    close(h);
    let mut steps = std::collections::BTreeMap::<Vec<u8>, Vec<Vec<u8>>>::new();
    let store = ecad_file::Store::open(std::path::Path::new(&path), false).unwrap();
    let mut each = |table: &str, key: &[u8], value: &[u8]| {
        if table == "transactions" {
            steps.entry(key[..16].to_vec()).or_default().push(value.to_vec());
        }
        Ok(())
    };
    store.reader().unwrap().raw_rows(&mut each).unwrap();
    drop(store);
    let long = steps.values().max_by_key(|s| s.len()).unwrap();
    let file = std::fs::read(&path).unwrap();
    let step = &long[long.len() / 2];
    let hits: Vec<usize> = (0..file.len() - step.len()).filter(|at| file[*at..].starts_with(step)).collect();
    assert!(!hits.is_empty());

    let file = std::path::Path::new(&path);
    let drive = ecad_store::dev::drive::Drive::at(file.parent().unwrap());
    let mut h = reopen(&path, 16);
    for at in hits {
        let page = (at / PAGE * PAGE) as u64;
        drive.damage(file, page..page + PAGE as u64);
    }
    assert_eq!(h.p(|p| p.file_status().read_only), None, "nothing of it is known yet");
    raw(&mut h, "switchbranch", json!({"branch": "Long"})).unwrap_err();
    raw(&mut h, "wire", json!({"points": [[200, 10], [260, 10]]})).unwrap();
    let shown = h.doc();
    h.project.autosave(&mut h.s, std::time::Instant::now());
    assert_eq!(h.p(|p| p.saving()), ecad_engine::Saving::ReadOnly);
    let why = h.p(|p| p.file_status().read_only).expect("read-only");
    assert!(why.contains("the file is damaged"), "{why}");
    let copy = d.path("copy.ecadproj");
    raw(&mut h, "saveas", json!({"path": copy})).unwrap();
    close(h);
    let mut h = reopen(&copy, 17);
    assert_eq!(h.p(|p| p.file_status().read_only), None);
    assert_eq!(h.doc().wires(), shown.wires());
    assert!(shown_bytes(&mut h, &kept).is_ok(), "the picture came along");
    close(h);
}

/// The first page of a picture is damaged, and with it the picture's place in the file, so that nothing could be written:
/// the project opens read-only and says why, and Save As makes a sound file with everything but that picture.
#[test]
fn a_damaged_first_page_of_a_picture_opens_read_only_and_save_as_keeps_the_rest() {
    let d = TempDir::new("image-first-page");
    let (mut h, path) = saved(&d, 5013);
    let image: ImageId = id(&add(&mut h, &d, "Photo.jpg", &photo_jpeg(1600, 900)), "image");
    let other: ImageId = id(&add(&mut h, &d, "Logo.png", &logo(300, 120)), "image");
    let (lost, kept) = (hash_of(&mut h, image), hash_of(&mut h, other));
    h.run("wire", json!({"points": [[200, 10], [260, 10]]})).unwrap();
    let shown = h.doc();
    close(h);
    let file = without_first_page(&path, &lost);
    std::fs::write(&path, &file).unwrap();

    let mut s = ecad_canvas::Session::empty();
    let (project, summary) = ecad_engine::ProjectHandle::open_file(&mut s, &path, 14).unwrap();
    assert!(summary.contains("Opened read-only: the file is damaged") && summary.contains("The picture \"Photo\" is lost"), "{summary}");
    let mut h = H { s, project, trail: Vec::new() };
    assert_eq!(h.doc(), shown);
    assert_eq!(image_checks(&mut h).len(), 1);
    let copy = d.path("copy.ecadproj");
    h.run("saveas", json!({"path": copy})).unwrap();
    assert!(h.p(|p| p.file_status().read_only.is_none()));
    h.run("undo", json!({})).unwrap();
    h.run("redo", json!({})).unwrap();
    close(h);
    assert!(std::fs::read(&path).unwrap() == file, "the damaged file is as it was");
    let mut h = reopen(&copy, 15);
    assert_eq!(h.doc(), shown);
    assert!(shown_bytes(&mut h, &kept).is_ok() && shown_bytes(&mut h, &lost).is_err());
    assert_eq!(image_checks(&mut h).len(), 1, "Checks names the lost picture");
    close(h);
}

/// One branch removes the image that the other places: the merge ends whole, and undo takes it back.
#[test]
fn a_merge_of_a_removed_image_and_one_placed_meanwhile_leaves_nothing_hanging() {
    let d = TempDir::new("image-merge");
    let (mut h, path) = saved(&d, 5011);
    add(&mut h, &d, "Logo.png", &logo(300, 120));
    raw(&mut h, "branch", json!({"name": "S"})).unwrap();
    raw(&mut h, "placeimage", json!({"image": "Logo", "at": [100, 100]})).unwrap();
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    raw(&mut h, "removeimage", json!({"image": "Logo"})).unwrap();
    let v = raw(&mut h, "merge", json!({"from": "S", "preview": true})).unwrap();
    for choice in v["conflicts"].as_array().into_iter().flatten() {
        assert!(choice["choices"].as_array().is_some_and(|c| c.len() > 1), "{choice}");
    }
    let choices: serde_json::Map<String, Value> =
        v["conflicts"].as_array().into_iter().flatten().map(|c| (c["id"].as_str().unwrap().to_string(), json!("bringback"))).collect();
    let v = raw(&mut h, "merge", json!({"from": "S", "choices": choices})).unwrap();
    assert_eq!(v["merged"], json!(true), "{v}");
    let doc = h.doc();
    assert_eq!((doc.images().len(), doc.placed_images().len()), (1, 1), "kept with the page that shows it");
    h.check();
    close(h);
    verify(&path);
}
