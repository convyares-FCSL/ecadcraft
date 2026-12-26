//! The 3D layout: devices stand where their placements say, relative to the plate, the rails and the door.

use ecad_solidcraft_plugin::exchange::{Face, read};
use ecad_solidcraft_plugin::layout::{Block, Piece, Plan, ROW_GAP_MM, Role, plan};

use crate::common::{door_device, example_text, plate_device, with_devices};

fn device<'a>(p: &'a Plan, tag: &str) -> (&'a Piece, &'a Block) {
    let piece = p.pieces.iter().find(|x| x.name == tag).unwrap();
    (piece, &piece.blocks[0])
}

fn named<'a>(p: &'a Plan, name: &str) -> &'a Block {
    p.pieces.iter().flat_map(|x| &x.blocks).find(|b| b.name == name).unwrap()
}

fn plan_of(text: String) -> Plan {
    plan(&read(text.as_bytes()).unwrap())
}

#[test]
fn a_device_on_a_rail_stands_on_it_and_one_on_the_plate_sits_on_the_plate() {
    let size = Some([45.0, 90.0, 75.0]);
    let p = plan_of(with_devices(vec![plate_device(1, [100.0, 600.0], size, 0, true), plate_device(2, [300.0, 300.0], size, 0, false)]));
    let (_, on_rail) = device(&p, "-K1");
    let (_, on_plate) = device(&p, "-K2");
    let rail = named(&p, "Rail 1");
    let plate = named(&p, "Mounting plate");
    assert_eq!(on_plate.max[1], plate.min[1], "a plate device touches the plate's front");
    assert_eq!(on_rail.max[1], rail.min[1], "a rail device touches the rail's front");
    assert!(on_rail.min[1] < on_plate.min[1], "the rail device reaches further towards the door");
    assert!(on_rail.min[0] < 100.0 && on_rail.max[0] > 100.0 && on_rail.min[2] < 600.0 && on_rail.max[2] > 600.0, "centred on its placement");
}

#[test]
fn a_quarter_turn_swaps_width_and_height_on_the_face() {
    let size = Some([20.0, 80.0, 50.0]);
    let p = plan_of(with_devices(vec![plate_device(1, [100.0, 300.0], size, 0, false), plate_device(2, [300.0, 300.0], size, 90, false)]));
    let (_, upright) = device(&p, "-K1");
    let (_, turned) = device(&p, "-K2");
    assert!(upright.size()[2] > upright.size()[0]);
    assert!(turned.size()[0] > turned.size()[2]);
    assert_eq!(upright.size()[1], turned.size()[1], "the depth does not turn");
}

#[test]
fn a_door_device_sits_inside_the_door_and_an_unplaced_one_beside_the_enclosure() {
    let p = plan_of(example_text());
    let (s01, door_dev) = device(&p, "-S01");
    let door = named(&p, "Door");
    let plate = named(&p, "Mounting plate");
    assert!(matches!(s01.role, Role::Device { face: Some(Face::Door), placeholder: true, .. }));
    assert_eq!(door_dev.min[1], door.max[1], "on the door's inside face");
    assert!(door_dev.max[1] < plate.min[1], "between the door and the plate");
    let (f01, row) = device(&p, "-F01");
    let right = p.pieces.iter().find(|x| x.role == Role::Enclosure).unwrap().blocks.iter().map(|b| b.max[0]).fold(f64::MIN, f64::max);
    assert!(matches!(f01.role, Role::Device { face: None, placeholder: true, .. }));
    assert!(row.min[0] > right, "set aside right of the enclosure");
}

#[test]
fn every_device_is_one_component_and_the_enclosure_holds_the_plate() {
    let x = read(example_text().as_bytes()).unwrap();
    let p = plan(&x);
    let devices = p.pieces.iter().filter(|x| matches!(x.role, Role::Device { .. })).count();
    assert_eq!(devices, x.devices.len());
    let plate = named(&p, "Mounting plate");
    let back = named(&p, "Enclosure back");
    assert!(back.min[0] <= plate.min[0] && back.max[0] >= plate.max[0] && back.min[2] <= plate.min[2] && back.max[2] >= plate.max[2]);
}

#[test]
fn a_door_device_off_centre_is_on_the_same_side_seen_from_the_front() {
    // The example's door is 600 wide and its plate 530, so the door's x = 100 is world X = 100 − 35 = 65.
    let p = plan_of(with_devices(vec![door_device(1, [100.0, 500.0], Some([40.0, 40.0, 50.0]))]));
    let (_, b) = device(&p, "-K1");
    let plate = named(&p, "Mounting plate");
    let door = named(&p, "Door");
    let centre = [(b.min[0] + b.max[0]) / 2.0, (b.min[2] + b.max[2]) / 2.0];
    assert!((centre[0] - 65.0).abs() < 1e-9 && (centre[1] - 465.0).abs() < 1e-9, "{centre:?}");
    assert!(centre[0] < (plate.min[0] + plate.max[0]) / 2.0, "left on the door is left in front of the plate");
    assert!(b.min[0] - door.min[0] < door.max[0] - b.max[0], "nearer the door's left edge than its right");
}

#[test]
fn devices_not_in_panel_stand_in_a_row_on_the_enclosure_floor() {
    let mut a = plate_device(1, [0.0, 0.0], Some([30.0, 60.0, 40.0]), 0, false);
    let mut b = plate_device(2, [0.0, 0.0], None, 0, false);
    a["placement"] = serde_json::Value::Null;
    b["placement"] = serde_json::Value::Null;
    let p = plan_of(with_devices(vec![a, b]));
    let walls = &p.pieces.iter().find(|x| x.role == Role::Enclosure).unwrap().blocks;
    let right = walls.iter().map(|b| b.max[0]).fold(f64::MIN, f64::max);
    let floor = walls.iter().map(|b| b.min[2]).fold(f64::MAX, f64::min);
    let (_, first) = device(&p, "-K1");
    let (_, second) = device(&p, "-K2");
    assert_eq!(first.min[0] - right, ROW_GAP_MM, "the gap from the enclosure");
    assert_eq!(second.min[0] - first.max[0], ROW_GAP_MM, "the gap between them");
    assert_eq!((first.min[2], second.min[2]), (floor, floor), "on the floor line");
}

/// Each run is a part of its own, so that it can be moved, copied and known again, and a cut-out is a hole where ECAD has it.
#[test]
fn each_run_is_a_part_with_its_ids_and_each_cut_out_a_hole_in_its_face() {
    let mut v = crate::common::example_value();
    let cut = |id: u32, face: &str| serde_json::json!({"id": format!("pni-{id:032x}"), "enclosure": v["enclosure"]["id"], "face": face, "at": [100.0, 500.0], "shape": {"round": 22.5}, "note": null});
    v["cut_outs"] = serde_json::json!([cut(1, "plate"), cut(2, "door")]);
    let p = plan_of(crate::common::sealed(v));
    let runs: Vec<(&str, &str, usize)> = p
        .pieces
        .iter()
        .filter_map(|x| if let Role::Run { id, run_type, .. } = &x.role { Some((id.as_str(), *run_type, x.blocks.len())) } else { None })
        .collect();
    assert_eq!(runs, [("pni-00000000000000000000000000000041", "slotted", 1), ("pni-00000000000000000000000000000040", "ts35x7.5", 1)]);
    let holes = |role: Role| p.pieces.iter().find(|x| x.role == role).unwrap().holes.iter().map(|h| h.at).collect::<Vec<_>>();
    // The door is 35 mm wider than the plate on each side.
    assert_eq!((holes(Role::Plate), holes(Role::Door)), (vec![[100.0, 500.0]], vec![[65.0, 465.0]]));
}
