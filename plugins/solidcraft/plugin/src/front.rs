//! Which way the cabinet looks: every place is measured as seen from the front, so one that looks another way is said in words.
//!
//! # Semantics
//! - The front of a cabinet is where its door is, seen from its mounting plate, along the way both are thin. Both are taken as the box round
//!   their large bodies, so a door that stands open is still before the plate.
//! - It is only said when the plate and the door agree. A plate that lies otherwise before a door that lies across the front is the wrong part,
//!   and with no door nobody can say which way the cabinet looks.
//! - SolidCraft's **Set as Front** gives its views another direction and moves nothing, so it is no way out: the cabinet has to be turned.
//!
//! Excludes: a door that stands open (`door`) and turning anything.

use crate::block::Block;
use crate::design::Built;
use crate::role::Role;
use crate::sheet::around_large;

/// The way (x, y or z) in which `b` is thin as a sheet is, if it is one.
fn thin(b: &Block) -> Option<usize> {
    let size = b.size();
    (0..3).find(|k| (0..3).all(|o| o == *k || size[*k] * 2.0 < size[o]))
}

/// How to turn the cabinet of `built` that does not look to the front, as a sentence without its end; `None` for one that does, or that
/// does not say.
pub(crate) fn turned_away(built: &[Built]) -> Option<String> {
    let sheet = |role: Role| {
        let blocks: Vec<Block> = built.iter().filter(|c| c.role == role).flat_map(|c| c.bodies.iter().map(|b| b.block.clone())).collect();
        around_large(role.name(), &blocks, 0.5)
    };
    let (plate, door) = (sheet(Role::Plate)?, sheet(Role::Door)?);
    let way = thin(&plate)?;
    let is_behind = door.centre()[way] > plate.centre()[way];
    let is_across = thin(&door) == Some(1);
    let (looks, how) = match (way, is_behind) {
        (1, true) => ("to the back", "by 180° about its height"),
        (0, true) if !is_across => ("to the right", "by 90° clockwise, seen from above"),
        (0, false) if !is_across => ("to the left", "by 90° anticlockwise, seen from above"),
        (2, true) if !is_across => ("up", "until it stands upright with the door in front"),
        (2, false) if !is_across => ("down", "until it stands upright with the door in front"),
        _ => return None,
    };
    Some(format!(
        "the door looks {looks} and not to the front, from where every place is measured: select the whole cabinet with all that is in it and turn it with Move {how}, so that SolidCraft's view Front shows the door. Set as Front is not enough, as it turns the view and not the cabinet"
    ))
}
