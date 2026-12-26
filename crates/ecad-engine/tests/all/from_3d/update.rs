//! What the commands take, ask, record and refuse.

use ecad_electrical::checks::images::Lost;
use ecad_model::objects::panel::in_3d::LinkTo3d;
use ecad_model::objects::underlay::AssetHash;
use serde_json::{Value, json};

use super::{Panel, design, move_to, of};
use crate::common::reopen;
use crate::history::branches_and_versions::verify;
use crate::images::commands::{break_asset, close};

fn views(p: &mut Panel) -> Vec<AssetHash> {
    ecad_electrical::panel::from_3d::views(&p.h.doc()).into_iter().collect()
}

#[test]
fn an_update_is_said_first_then_done_in_one_step_that_undo_takes_back_and_its_views_are_in_the_file() {
    let (mut p, mut d) = Panel::linked("from3d-step", 7101);
    let [k1, k2] = p.k;
    move_to(&mut d, k1, 330.0);
    p.send(&d);
    let before = p.steps();
    let info = p.info().unwrap();
    assert_eq!(p.steps(), before, "looking records nothing");
    assert_eq!((info["changes"].as_array().unwrap().len(), &info["questions"]), (1, &json!([])), "{info}");

    let (was, other) = (p.x(k1), p.x(k2));
    let v = p.update().unwrap();
    assert_eq!((p.steps(), &v["changed"], &v["drawing"]), (before + 1, &json!(true), &info["drawing"]), "{v}");
    assert_eq!((p.x(k1), p.x(k2)), (330.0, other));
    assert!(p.h.p(|p| p.ledger.persisted() == p.ledger.head()), "written at once: the journal holds no views");

    // The same drawing again is nothing new.
    let again = p.update().unwrap();
    assert_eq!((p.steps(), &again["changed"]), (before + 1, &json!(false)), "{again}");
    assert_eq!(p.info().unwrap()["taken_already"], json!(true));

    p.h.run("u", Value::Null).unwrap();
    assert_eq!(p.x(k1), was);
    assert_eq!(p.info().unwrap()["changes"], info["changes"], "undone, the same change is offered again");
    p.h.run("redo", Value::Null).unwrap();
    assert_eq!(p.x(k1), 330.0);

    let views = views(&mut p);
    assert!(!views.is_empty());
    let (path, _dir) = (p.path.clone(), p.dir);
    close(p.h);
    verify(&path);
    let mut h = reopen(&path, 9);
    for v in views {
        assert!(h.project.picture(&mut h.s, &v).unwrap().is_ok(), "{}", v.hex());
    }
    close(h);
}

#[test]
fn a_question_records_nothing_until_it_is_answered_for_that_very_drawing() {
    let (mut p, mut d) = Panel::linked("from3d-ask", 7102);
    let [k1, k2] = p.k;
    move_to(&mut d, k1, 330.0);
    of(&mut d, k2)["size"] = json!([54.0, 90.0, 75.0]);
    p.send(&d);
    let (before, was) = (p.steps(), p.x(k1));
    let asked = p.update().unwrap();
    assert_eq!((p.steps(), p.x(k1), &asked["changed"]), (before, was, &json!(false)), "{asked}");
    let q = asked["questions"].as_array().unwrap();
    assert_eq!(q.len(), 1, "{asked}");
    assert!(q[0]["said"].as_str().unwrap().contains("54"), "{asked}");
    let answer = |a: &str| json!([{"question": q[0]["question"], "answer": a}]);
    let give = |p: &mut Panel, drawing: &Value, answers: Value| {
        let mut params = json!({"location": "+CP1", "answers": answers});
        if !drawing.is_null() {
            params["drawing"] = drawing.clone();
        }
        p.h.run("panelfrom3d", params)
    };

    let e = give(&mut p, &Value::Null, answer("in3d")).unwrap_err();
    assert!(e.contains("`drawing`"), "{e}");
    let e = give(&mut p, &asked["drawing"], json!([])).unwrap_err();
    assert!(e.contains("Not answered yet"), "{e}");
    let two = json!([{"question": q[0]["question"], "answer": "ecad"}, {"question": q[0]["question"], "answer": "in3d"}]);
    assert!(give(&mut p, &asked["drawing"], two).is_err());

    // Sent again in between: the answers were for the other one.
    move_to(&mut d, k1, 340.0);
    p.send(&d);
    let e = give(&mut p, &asked["drawing"], answer("in3d")).unwrap_err();
    assert!(e.contains("sent again"), "{e}");
    assert_eq!(p.steps(), before, "nothing refused recorded anything");

    let now = p.update().unwrap()["drawing"].clone();
    let done = give(&mut p, &now, answer("in3d")).unwrap();
    assert_eq!((p.steps(), &done["changed"], p.x(k1)), (before + 1, &json!(true), 340.0), "{done}");
    let size = p.h.doc().devices()[&k2].datasheet.size.unwrap();
    assert_eq!(size.width.0, 54.0);
}

#[test]
fn a_detached_panel_stays_as_it_is_until_it_follows_again() {
    let mut p = Panel::new("from3d-detach", 7103);
    for command in ["paneldetach", "panelfollow"] {
        let e = p.h.run(command, json!({"location": "+CP1"})).unwrap_err();
        assert!(e.contains("has taken no drawing from 3D"), "{e}");
    }
    let first = p.design();
    p.send(&first);
    p.update().unwrap();
    let mut d = p.design();
    let k1 = p.k[0];
    let kept = p.h.doc();
    let before = p.steps();
    let v = p.h.run("paneldetach", json!({"location": "+CP1"})).unwrap();
    assert_eq!((&v["changed"], p.steps()), (&json!(true), before + 1), "{v}");
    let v = p.h.run("paneldetach", json!({"enclosure": p.enclosure})).unwrap();
    assert_eq!((&v["changed"], p.steps()), (&json!(false), before + 1), "{v}");
    let now = p.h.doc();
    assert_eq!((now.representations(), now.panel_items()), (kept.representations(), kept.panel_items()), "pictures included");

    move_to(&mut d, k1, 330.0);
    p.send(&d);
    for e in [p.info().unwrap_err(), p.update().unwrap_err()] {
        assert!(e.contains("Follow 3D again"), "{e}");
    }
    p.h.run("panelfollow", json!({"location": "+CP1"})).unwrap();
    assert_eq!(p.h.doc().enclosures(), kept.enclosures(), "following again changes nothing by itself");
    p.h.run("u", Value::Null).unwrap();
    assert_eq!(p.h.doc().enclosures()[&p.enclosure].in_3d.as_ref().unwrap().link, LinkTo3d::Detached);
    p.h.run("redo", Value::Null).unwrap();
    p.update().unwrap();
    assert_eq!(p.x(k1), 330.0);
}

#[test]
fn a_part_view_the_file_lost_is_named_and_the_same_drawing_puts_it_back() {
    for (seed, damaged) in [(7104, false), (7105, true)] {
        let (mut p, _) = Panel::linked(if damaged { "from3d-damaged" } else { "from3d-missing" }, seed);
        let view = ecad_electrical::panel::footprint_of(&p.h.doc(), p.k[0]).unwrap().place.in_3d.unwrap().shape.unwrap().picture.view;
        let Panel { h, dir, path, enclosure, k } = p;
        close(h);
        break_asset(&path, &view, damaged);
        let mut p = Panel { h: reopen(&path, seed + 100), dir, path, enclosure, k };
        p.link();
        if damaged {
            // Whoever draws it finds it out.
            assert_eq!(p.h.project.picture(&mut p.h.s, &view).unwrap().unwrap_err(), Lost::Damaged);
        }
        let rows = p.which("view-lost");
        assert_eq!(rows.len(), 1, "damaged {damaged}: {rows:?}");
        let before = p.steps();
        let v = p.update().unwrap();
        assert_eq!((&v["changed"], p.steps()), (&json!(false), before), "{v}");
        assert!(p.rows("view-lost").is_empty());
        assert!(p.h.project.picture(&mut p.h.s, &view).unwrap().is_ok());
        let Panel { h, path, dir: _dir, .. } = p;
        close(h);
        verify(&path);
    }
}

#[test]
fn a_design_of_the_export_differs_in_nothing() {
    let mut p = Panel::new("from3d-same", 7106);
    let x = p.h.run("panelexport", json!({"location": "+CP1"})).unwrap()["exchange"].clone();
    p.send(&design(&x));
    let info = p.info().unwrap();
    assert_eq!((&info["changes"], &info["questions"], &info["left_out"]), (&json!([]), &json!([]), &json!([])), "{info}");
}

/// "0 changes" of an update that brings every picture would be taken for nothing to do.
#[test]
fn the_new_pictures_an_update_brings_are_said_before_it() {
    let mut p = Panel::new("from3d-pictures", 7107);
    let mut d = p.design();
    p.send(&d);
    let info = p.info().unwrap();
    let said = |v: &Value| v["pictures"].as_array().unwrap().iter().map(|l| l["said"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(said(&info), ["the plate: new picture", "the door: new picture", "-K01: new picture", "-K02: new picture"]);
    assert_eq!(info["message"], json!("+CP1: 0 changes, 4 new pictures, 0 questions."));
    p.update().unwrap();
    let info = p.info().unwrap();
    assert_eq!((said(&info), &info["message"]), (vec![], &json!("+CP1: nothing new from 3D.")));

    let k1 = p.k[0];
    of(&mut d, k1)["lines"] = json!([{"line": [0, 0, 1000, 1000]}]);
    p.send(&d);
    let info = p.info().unwrap();
    assert_eq!((said(&info), &info["message"]), (vec!["-K01: new picture".to_string()], &json!("+CP1: 0 changes, 1 new picture, 0 questions.")));
    assert_eq!(p.update().unwrap()["message"], json!("+CP1: -K01: new picture."));

    // A device that is moved too is a change, and is not counted twice.
    of(&mut d, k1)["lines"] = json!([{"line": [0, 0, 2000, 1000]}]);
    move_to(&mut d, k1, 330.0);
    p.send(&d);
    assert_eq!(p.info().unwrap()["message"], json!("+CP1: 1 change, 0 questions."));
}
