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
    let keys: Vec<PointKey> = points.iter().map(|p| p.key.clone()).collect();
    let pairs = || keys.as_chunks::<2>().0.iter().map(|pair| pair.to_vec());
    let main_poles = |moves: WayMoves| {
        let pole = |points| FunctionWay { pole: PoleKind::No, points, power: true, moves, closed_in: Vec::new() };
        pairs().map(pole).collect::<Vec<_>>()
    };
    let kind = match s.key {
        K::Pbno | K::Pbnc => Some(FunctionKind::Button),
        K::Sel | K::Swco => Some(FunctionKind::Switch),
        K::Isolator3 => Some(FunctionKind::Disconnect),
        _ => None,
    };
    let ways = match s.key {
        K::Isolator3 | K::Rcd2 | K::Rcd4 => main_poles(WayMoves::WithDevice),
        // They stay joined: only its trip contacts move.
        K::Overload3 => main_poles(WayMoves::Never),
        _ => {
            let mut left = keys.iter().cloned();
            let mut drawn = |(pole, power): &(PoleKind, bool)| {
                let count = if *pole == PoleKind::Co { 3 } else { 2 };
                FunctionWay {
                    pole: *pole,
                    points: left.by_ref().take(count).collect(),
                    power: *power,
                    moves: WayMoves::WithDevice,
                    closed_in: Vec::new(),
                }
            };
            s.poles.iter().map(&mut drawn).collect()
        }
    };
    let mut out = Behaviour { main: Function { kind, ways, ..Function::default() }, ..Behaviour::default() };
    match s.key {
        K::Coil | K::Ssrin => _ = out.main.points.insert(PointUse::Coil, keys.clone()),
        // Two coils, each a load by itself.
        K::Valve2 => {
            let names = [text!(FunctionKey, "coil_1"), text!(FunctionKey, "coil_2")];
            let coil = |points| Function { kind: Some(FunctionKind::Load), points: [(PointUse::Points, points)].into(), ..Function::default() };
            out.further = names.into_iter().zip(pairs().map(coil)).collect();
        }
        _ => {}
    }
    out
}
