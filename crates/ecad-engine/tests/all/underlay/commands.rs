//! A DXF as a page's background: placed on any kind of page from a file or from text, drawn on its own locked layer, fitted
//! inside the frame above the title block, moved, scaled, deleted and undone; and gone with its page.

use crate::common::{H, id, place, tmp_dir};

use ecad_engine::Mapped;
use ecad_engine::panel::draw::PanelObject;
use ecad_engine::underlay::draw::LAYER;
use ecad_model::{PageId, Underlay, UnderlayId};
use serde_json::{Value, json};

const SEED: u64 = 0x25_0503;

fn line(layer: &str, a: (f64, f64), b: (f64, f64)) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1)
}

/// A frame `w` by `h` on `VISIBLE` with its bottom-left corner at `from`, and `extra` entities.
fn frame(from: (f64, f64), w: f64, h: f64, extra: &str) -> String {
    let (x, y) = from;
    let c = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    let sides: String = (0..4).map(|i| line("VISIBLE", c[i], c[(i + 1) % 4])).collect();
    format!("0\nSECTION\n2\nENTITIES\n{sides}{extra}0\nENDSEC\n0\nEOF\n")
}

fn dxf() -> String {
    frame((10.0, 10.0), 200.0, 100.0, "")
}

/// A schematic page (the first), and `+CP1` with one device and a panel layout page.
fn project() -> (H, PageId, PageId) {
    let mut h = H::new(SEED);
    let schematic = h.doc().page_order()[0];
    let d = place(&mut h, "coil", (100.0, 100.0))["device"].clone();
    h.run("setprop", json!({"device": d, "key": "location", "value": "+CP1"})).unwrap();
    let layout = id(&h.run("newpage", json!({"location": "+CP1"})).unwrap(), "page");
    (h, schematic, layout)
}

/// The entities of the background drawing on `page`, which is shown: what each maps to, and the lowest and highest corner of its lines.
fn drawn(h: &mut H, page: PageId) -> (Vec<Option<Mapped>>, [[f64; 2]; 2]) {
    h.activate(page);
    let on: Vec<_> = h.pv(|p, pg| pg.entities_of(p, page)).into_iter().filter(|e| e.common.layer == LAYER).collect();
    let mut corners = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
    for e in &on {
        let ecad_canvas::doc::EntityKind::Line(l) = &e.kind else { continue };
        for p in [l.a, l.b] {
            corners[0] = [corners[0][0].min(p.x), corners[0][1].min(p.y)];
            corners[1] = [corners[1][0].max(p.x), corners[1][1].max(p.y)];
        }
    }
    (on.into_iter().map(|e| h.mapped(page, e.handle)).collect(), corners)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn log_len(h: &mut H) -> usize {
    h.p(|p| p.ledger.log().len())
}

fn on(h: &mut H, page: PageId) -> Underlay {
    h.doc().underlay_on(page).unwrap_or_else(|| panic!("no background")).1.clone()
}

#[test]
fn a_dxf_is_the_background_of_any_kind_of_page_in_one_step() {
    let (mut h, schematic, layout) = project();
    let dir = tmp_dir("underlay");
    let file = dir.join("room.dxf");
    std::fs::write(&file, dxf()).unwrap();
    for page in [schematic, layout] {
        h.activate(page);
        let before = log_len(&mut h);
        // With no page named it goes on the one shown.
        let v = h.run("underlay", json!({"path": file.to_str().unwrap()})).unwrap();
        assert_eq!(log_len(&mut h), before + 1, "one transaction");
        assert_eq!((id::<PageId>(&v, "page"), &v["skipped"]), (page, &json!("")), "{v}");
        let underlay: UnderlayId = id(&v, "underlay");
        let (parts, _) = drawn(&mut h, page);
        assert_eq!(parts.len(), 4);
        assert!(parts.iter().all(|m| *m == Some(Mapped::Panel(PanelObject::Underlay(underlay)))), "{parts:?}");
        h.check();
    }
    assert!(h.s.state().unwrap().doc.layers.iter().any(|l| l.name == LAYER && l.locked), "its layer is locked");

    // The project has its own copy: the file can go.
    std::fs::remove_file(&file).unwrap();
    h.activate(schematic);
    h.activate(layout);
    assert_eq!(drawn(&mut h, layout).0.len(), 4);
    let info = h.run("underlayinfo", json!({"page": layout})).unwrap();
    assert_eq!(info["source"], json!(file.to_str().unwrap()), "{info}");
    // It names no device and raises no check.
    assert!(ecad_engine::checks::all(&h.doc(), 0.1).iter().all(|c| !c.kind.name().contains("underlay")));
    let _ = std::fs::remove_dir_all(dir);
}

/// A copy of a page leaves the background behind, and says so.
#[test]
fn a_duplicated_page_says_its_background_is_not_copied() {
    let (mut h, schematic, _) = project();
    h.run("underlay", json!({"page": schematic, "dxf": dxf()})).unwrap();
    let v = h.run("duplicatepage", json!({"page": schematic})).unwrap();
    assert!(v["message"].as_str().unwrap().ends_with("not copied: the background drawing."), "{v}");
    assert!(h.doc().underlay_on(id(&v, "page")).is_none());
    assert!(h.doc().underlay_on(schematic).is_some());
    h.check();
}

/// Wherever the DXF has its origin, and however large it is, all of it lies inside the frame above the title block.
#[test]
fn it_is_fitted_inside_the_frame_above_the_title_block() {
    for (from, w, high) in [((0.0, 0.0), 420.0, 297.0), ((-5000.0, 3000.0), 90.0, 40.0), ((2000.0, -900.0), 6000.0, 2500.0)] {
        let (mut h, page, _) = project();
        h.run("underlay", json!({"page": page, "dxf": frame(from, w, high, "")})).unwrap();
        let doc = h.doc();
        let spec = ecad_model::document::sheet::sheet_of(&doc, page);
        let m = ecad_model::document::sheet::margins_of(&doc, page);
        let floor = m.bottom + ecad_model::document::sheet::keep_out(&doc, page);
        let u = on(&mut h, page);
        let [lo, hi] = drawn(&mut h, page).1;
        assert!(near(lo[0], u.at.x) && near(lo[1], u.at.y), "`at` is its bottom-left corner: {lo:?} and {u:?}");
        assert!(near(hi[0] - lo[0], w * u.scale) && near(hi[1] - lo[1], high * u.scale), "{lo:?} {hi:?} {u:?}");
        assert!(lo[0] >= m.left - 1e-9 && lo[1] >= floor - 1e-9, "{lo:?}");
        assert!(hi[0] <= f64::from(spec.width) - m.right + 1e-9 && hi[1] <= f64::from(spec.height) - m.top + 1e-9, "{hi:?}");
    }
}

#[test]
fn it_is_moved_and_scaled_and_each_step_is_undone() {
    let (mut h, page, _) = project();
    h.run("underlay", json!({"page": page, "dxf": dxf(), "at": [40, 60], "scale": 0.5})).unwrap();
    let first = on(&mut h, page);
    let [lo, hi] = drawn(&mut h, page).1;
    assert!([(lo[0], 40.0), (lo[1], 60.0), (hi[0], 140.0), (hi[1], 110.0)].into_iter().all(|(a, b)| near(a, b)), "{lo:?} {hi:?}");

    h.run("modifyunderlay", json!({"page": page, "scale": 1.0, "at": [50, 70]})).unwrap();
    let [lo, hi] = drawn(&mut h, page).1;
    assert!([(lo[0], 50.0), (lo[1], 70.0), (hi[0], 250.0), (hi[1], 170.0)].into_iter().all(|(a, b)| near(a, b)), "{lo:?} {hi:?}");
    let before = log_len(&mut h);
    h.run("modifyunderlay", json!({"page": page, "scale": 1.0})).unwrap();
    assert_eq!(log_len(&mut h), before, "nothing to change: nothing recorded");
    h.run("undo", json!({})).unwrap();
    assert_eq!(on(&mut h, page), first);

    h.run("deleteunderlay", json!({"page": page})).unwrap();
    assert!(h.doc().underlays().is_empty() && drawn(&mut h, page).0.is_empty());
    h.run("undo", json!({})).unwrap();
    assert_eq!(on(&mut h, page), first);
    assert_eq!(drawn(&mut h, page).0.len(), 4);
    h.check();
}

#[test]
fn what_cannot_be_placed_or_changed_is_refused_in_words_and_records_nothing() {
    let (mut h, page, layout) = project();
    h.run("underlay", json!({"page": layout, "dxf": dxf()})).unwrap();
    let before = log_len(&mut h);
    let missing = std::env::temp_dir().join(format!("ecad no drawing {}.dxf", ecad_store::disk::unique()));
    let empty = "0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n";
    for (command, params, words) in [
        ("underlay", json!({"page": layout, "dxf": dxf()}), "already has a background drawing"),
        ("underlay", json!({"page": page, "dxf": "not a drawing"}), "DXF"),
        ("underlay", json!({"page": page, "dxf": empty}), ""),
        ("underlay", json!({"page": page, "path": missing.to_str().unwrap()}), "Cannot read"),
        ("underlay", json!({"page": page, "path": "a.dxf", "dxf": dxf()}), "not both"),
        ("underlay", json!({"page": page}), "`path`"),
        ("underlay", json!({"page": page, "dxf": dxf(), "scale": 1000.0}), "cannot be placed"),
        ("modifyunderlay", json!({"page": layout, "scale": 0.0}), "cannot be changed"),
        ("modifyunderlay", json!({"page": page, "scale": 1.0}), "no background drawing"),
        ("deleteunderlay", json!({"page": page}), "no background drawing"),
        ("underlayinfo", json!({"page": page}), "no background drawing"),
    ] {
        let e = h.run(command, params.clone()).expect_err(&format!("{command} {params}"));
        assert!(e.contains(words), "{command} {params}: {e}");
    }
    assert_eq!(log_len(&mut h), before, "nothing recorded");
}

/// A deleted page takes its drawing in the same step, and so does an enclosure deleted with its layout page.
#[test]
fn it_goes_and_comes_back_with_its_page() {
    let (mut h, page, layout) = project();
    for on_page in [page, layout] {
        h.run("underlay", json!({"page": on_page, "dxf": dxf()})).unwrap();
    }
    let all = h.doc().underlays().clone();
    for (command, params, gone) in [("deletepage", json!({"page": page}), page), ("deleteenclosure", json!({"location": "+CP1"}), layout)] {
        h.activate(if gone == page { layout } else { page });
        let before = log_len(&mut h);
        h.run(command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
        assert_eq!(log_len(&mut h), before + 1, "one transaction");
        assert!(!h.doc().pages().contains_key(&gone) && h.doc().underlay_on(gone).is_none(), "{command}");
        h.check();
        h.run("undo", json!({})).unwrap();
        assert_eq!(*h.doc().underlays(), all, "{command}");
        assert_eq!(drawn(&mut h, gone).0.len(), 4);
        h.check();
    }
}

#[test]
fn a_path_under_the_project_folder_is_kept_relative_and_read_from_there() {
    let (mut h, page, layout) = project();
    let dir = tmp_dir("underlay-relative");
    h.run("saveas", json!({"path": dir.join("p.ecadproj").to_str().unwrap()})).unwrap();
    std::fs::create_dir_all(dir.join("plans")).unwrap();
    let file = dir.join("plans").join("room.dxf");
    std::fs::write(&file, dxf()).unwrap();
    h.run("underlay", json!({"page": page, "path": file.to_str().unwrap()})).unwrap();
    h.run("underlay", json!({"page": layout, "path": "plans/room.dxf"})).unwrap();
    let kept = |h: &mut H, page| on(h, page).source.map(|p| p.as_str().to_string());
    assert_eq!((kept(&mut h, page), kept(&mut h, layout)), (Some("plans/room.dxf".into()), Some("plans/room.dxf".into())));

    // A path outside the folder is kept as given.
    let other = tmp_dir("underlay-elsewhere");
    let elsewhere = other.join("x.dxf");
    std::fs::write(&elsewhere, dxf()).unwrap();
    h.run("deleteunderlay", json!({"page": page})).unwrap();
    h.run("underlay", json!({"page": page, "path": elsewhere.to_str().unwrap()})).unwrap();
    assert_eq!(kept(&mut h, page), Some(elsewhere.to_str().unwrap().to_string()));
    // An export to a relative path lands in the project's folder.
    h.run("panelexport", json!({"location": "+CP1", "path": "plans/+CP1.panel.json"})).unwrap();
    assert!(dir.join("plans").join("+CP1.panel.json").is_file());
    for d in [dir, other] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The recovery journal holds steps and no bytes: a crash right after the drawing is placed must find its bytes in the file.
#[test]
fn it_is_there_after_a_crash_right_after_it_was_placed() {
    let (mut h, page, _) = project();
    let dir = tmp_dir("underlay-crash");
    let path = dir.join("p.ecadproj").display().to_string();
    h.cfg(|p| {
        p.storage.persistence = ecad_engine::Persistence::File;
        p.display.view_settings = ecad_engine::cables::views::Settings::at(dir.join("settings"));
    });
    h.run("saveas", json!({"path": path})).unwrap();
    h.run("underlay", json!({"page": page, "dxf": dxf()})).unwrap();
    let live = h.doc();
    // Gone without a close, as a kill leaves it.
    drop(h);
    let (mut h, summary) = crate::project::saving::open(&dir, &path);
    assert_eq!(h.doc(), live, "{summary}");
    let u: &Underlay = live.underlays().values().next().unwrap();
    assert!(h.p(|p| p.ledger.asset(&u.dxf)).is_some(), "the drawing itself is there: {summary}");
}

/// What the reader cannot draw is counted and said, by the placing and by the read.
#[test]
fn what_is_not_drawn_is_said() {
    let (mut h, page, _) = project();
    let hatch = "0\nHATCH\n8\nVISIBLE\n2\nSOLID\n";
    let v: Value = h.run("underlay", json!({"page": page, "dxf": frame((0.0, 0.0), 100.0, 50.0, hatch)})).unwrap();
    assert!(v["skipped"].as_str().unwrap().contains("1 "), "{v}");
    assert_eq!(h.run("underlayinfo", json!({"page": page})).unwrap()["skipped"], v["skipped"]);
}
