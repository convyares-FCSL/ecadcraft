//! The outline of a device from the cabinet's left: taken without a question, kept with ECAD's whole depth and its height as it stands,
//! and named when nothing else of its device is new.

use ecad_model::objects::panel::in_3d::ShapeIn3d;
use ecad_model::objects::panel::{DeviceSize, Mounting, Size2};

use super::*;

fn shape_of(e: &Ecad, d: DeviceId) -> ShapeIn3d {
    e.place(d).unwrap().in_3d.unwrap().shape.unwrap()
}

/// What the outline of `d` belongs to.
fn fits(e: &Ecad, d: DeviceId) -> Size2 {
    shape_of(e, d).from_left.unwrap().fits
}

#[test]
fn an_update_that_brings_only_outlines_says_so_in_one_line() {
    let mut ecad = Ecad::new(project());
    let mut design = Design::import(ecad.doc());
    for d in [K01, K02, K03] {
        design.outlined(d, false);
    }
    ecad.update(&design.send(), &[]);
    assert_eq!(shape_of(&ecad, K01).from_left, None);

    design.import_again(ecad.doc());
    design.outlined(K01, true);
    let one = ecad.update(&design.send(), &[]);
    assert_eq!(one.said.english(), "-K01: new outline from the side");
    design.outlined(K02, true);
    design.outlined(K03, true);
    let sent = design.send();
    let p = ecad.plan(&sent);
    assert!(p.questions.is_empty() && p.changes.is_empty());
    assert_eq!(
        p.pictures.iter().map(|l| l.said.english()).collect::<Vec<_>>(),
        ["-K02: new outline from the side", "-K03: new outline from the side"]
    );
    let two = ecad.update(&sent, &[]);
    assert_eq!(two.said.english(), "2 devices: new outline from the side");
    let outline = shape_of(&ecad, K01).from_left.unwrap();
    assert_eq!((outline.view, outline.fits), (shape_of(&ecad, K03).from_left.unwrap().view, Size2::new(75.0, 90.0)), "equal parts share one");
    assert!(two.views.contains_key(&outline.view), "its bytes come with the step");

    assert!(ecad.plan(&sent).is_nothing_new());
    assert_eq!(ecad.update(&sent, &[]).said.english(), "Nothing new from 3D");
}

/// The picture from the front stays with the size it was made for, whatever the depth becomes.
#[test]
fn a_changed_depth_is_the_outlines_alone() {
    let (mut ecad, mut design) = linked();
    let front = shape_of(&ecad, K01).picture;
    design.resize(K01, [45.0, 90.0, 82.0]);
    let sent = design.send();
    ecad.update(&sent, &[(Thing::Device(K01), What::Size, Answer::Ecad)]);
    assert_eq!(shape_of(&ecad, K01).picture, front);
    assert_eq!(fits(&ecad, K01), Size2::new(75.0, 90.0), "it belongs to the depth that was kept");
    design.resize(K01, [45.0, 90.0, 84.0]);
    ecad.update(&design.send(), &[(Thing::Device(K01), What::Size, Answer::In3d)]);
    assert_eq!((shape_of(&ecad, K01).picture, fits(&ecad, K01)), (front, Size2::new(84.0, 90.0)));

    // A depth typed later leaves it out of date until 3D sends another.
    ecad.device(K01, |d| d.datasheet.size = Some(DeviceSize::new(45.0, 90.0, Some(60.0))));
    ecad.update(&design.send(), &[]);
    assert_eq!(fits(&ecad, K01), Size2::new(84.0, 90.0));
}

/// Turned, it is as high as it is wide. With no depth in ECAD it belongs to that in 3D, so that typing that depth is enough.
#[test]
fn it_is_as_high_as_the_device_stands_and_may_wait_for_a_depth() {
    let (mut ecad, mut design) = linked();
    design.device(K01)["placement"]["turn"] = json!(90);
    ecad.update(&design.send(), &[]);
    assert_eq!(fits(&ecad, K01), Size2::new(75.0, 45.0));

    ecad.device(K02, |d| d.datasheet.size = Some(DeviceSize::new(45.0, 90.0, None)));
    design.resize(K02, [45.0, 90.0, 70.0]);
    ecad.update(&design.send(), &[(Thing::Device(K02), What::Size, Answer::Ecad)]);
    assert_eq!(fits(&ecad, K02), Size2::new(70.0, 90.0));
}

/// Of a device through the door it is the whole: what stands before the door and what is behind.
#[test]
fn a_device_through_the_door_has_all_its_depth_in_it() {
    let (mut ecad, mut design) = linked();
    ecad.device(S01, |d| d.datasheet.mounting = Some(Mounting::Door));
    design.resize_through(S01, [30.0, 30.0, 58.0], 10.0);
    ecad.update(&design.send(), &[(Thing::Device(S01), What::Size, Answer::In3d), (Thing::Device(S01), What::Behind, Answer::In3d)]);
    let sheet = ecad.doc().devices()[&S01].datasheet.clone();
    assert_eq!((sheet.size.and_then(|s| s.depth), sheet.behind), (Some(Mm(10.0)), Some(Mm(48.0))));
    assert_eq!(fits(&ecad, S01), Size2::new(58.0, 30.0));
}
