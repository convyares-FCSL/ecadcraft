//! The 3D layout: devices stand where their placements say, relative to the plate, the rails and the door.

use ecad_solidcraft_plugin::exchange::{Face, read};
use ecad_solidcraft_plugin::layout::{Block, Piece, Plan, Role, plan};

use crate::common::{example_text, plate_device, with_devices};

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
