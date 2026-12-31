//! What the built-in symbols say of the device they draw: how a switch is worked, the contacts and poles, and the points of a
//! coil. It is part of their definitions, as it is of a symbol of the project's own.
//!
//! # Semantics
//! - A kind is said only where the stored type of the device leaves it open: whether a switch worked by hand springs back, stays or
//!   isolates. A lamp or a breaker has it in its type.
//! - Contacts and poles are in the order of the symbol's points.
//!
//! Excluded: what a kind does ([`ecad_model::objects::behaviour`] says what each is).

use ecad_model::objects::behaviour::{Behaviour, Function, FunctionKey, FunctionKind, FunctionWay, PointUse, WayMoves};
use ecad_model::objects::devices::PoleKind;
use ecad_model::{ConnectionPointDef, PointKey, text};

use super::{Starter, StarterKey as K};

/// What the symbol of `s`, with these points, says.
pub(super) fn of(s: &Starter, points: &[ConnectionPointDef]) -> Behaviour {
    if let Some(says) = super::controls::says(s.key) {
        return says;
    }
    let keys: Vec<PointKey> = points.iter().map(|p| p.key.clone()).collect();
    let pairs = || keys.as_chunks::<2>().0.iter().map(|pair| pair.to_vec());
    let main_poles = |moves: WayMoves| {
        let pole = |points| FunctionWay { pole: PoleKind::No, points, power: true, moves, closed_in: Vec::new() };
        pairs().map(pole).collect::<Vec<_>>()
    };
    let kind = if matches!(s.key, K::Pbno | K::Pbnc) {
        Some(FunctionKind::Button)
    } else if matches!(s.key, K::Sel | K::Swco) {
        Some(FunctionKind::Switch)
    } else {
        (s.key == K::Isolator3).then_some(FunctionKind::Disconnect)
    };
    let ways = if matches!(s.key, K::Isolator3 | K::Rcd2 | K::Rcd4) {
        main_poles(WayMoves::WithDevice)
    } else if s.key == K::Overload3 {
        // They stay joined: only its trip contacts move.
        main_poles(WayMoves::Never)
    } else {
        let mut left = keys.iter().cloned();
        let drawn = |(pole, power): &(PoleKind, bool)| {
            let count = if *pole == PoleKind::Co { 3 } else { 2 };
            let points = left.by_ref().take(count).collect();
            FunctionWay { pole: *pole, points, power: *power, moves: WayMoves::WithDevice, closed_in: Vec::new() }
        };
        s.poles.iter().map(drawn).collect()
    };
    let mut out = Behaviour { main: Function { kind, ways, ..Function::default() }, ..Behaviour::default() };
    if matches!(s.key, K::Coil | K::Ssrin) {
        out.main.points.insert(PointUse::Coil, keys.clone());
    }
    if s.key == K::Valve2 {
        // Two coils, each a load by itself.
        let names = [text!(FunctionKey, "coil_1"), text!(FunctionKey, "coil_2")];
        let coil = |points| Function { kind: Some(FunctionKind::Load), points: [(PointUse::Points, points)].into(), ..Function::default() };
        out.further = names.into_iter().zip(pairs().map(coil)).collect();
    }
    out
}
