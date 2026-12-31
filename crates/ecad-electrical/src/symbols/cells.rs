//! The PLC channel-cell shapes and their graphics.

use super::*;

use crate::plc::points::Wiring;

/// A PLC channel cell: `Kind::Channel`, every point quiet.
pub(super) const fn cell(key: StarterKey, name: &'static str, aliases: &'static [&'static str], w: Wiring, id: DefinitionId) -> Starter {
    st(key, name, aliases, Kind::Channel(w), id).quiet_at(Quiet::All)
}

/// The width of a slot terminal's symbol: one step of a cell's points, mm.
pub(crate) const TERMINAL_WIDTH: f64 = crate::plc::points::POINT_PITCH;

/// A cell's width and its points (role, x): its wiring's data ([`crate::plc::points::cell_shape`]).
pub(crate) fn cell_shape(key: StarterKey) -> Option<(f64, Vec<(ecad_model::ChannelRole, f64)>)> {
    crate::plc::points::cell_shape(key)
}

/// The line of a cell's points: its top edge, local y.
pub(crate) const CELL_TOP: f64 = 5.0;
/// The header band under the top edge (the dividers), mm.
pub(crate) const HEADER_BAND: f64 = 10.0;
/// The mark band under the header, mm; a cell's mark sits at its centre.
pub(crate) const MARK_BAND: f64 = 15.0;
/// The name band at the built-in text styles, mm (at least 12.5).
pub(crate) const NAME_BAND: f64 = 12.5;
/// A channel text's end under the frame's bottom edge, mm.
pub(crate) const OUTSIDE_GAP: f64 = 2.0;
/// The frame's depth under the top edge at the built-in text styles: header, mark and name bands.
pub(crate) const FRAME_DEPTH: f64 = HEADER_BAND + MARK_BAND + NAME_BAND;
/// The height of a role name drawn under its pin, mm (`point_label`'s built-in).
pub(crate) const ROLE_H: f64 = 1.5;
/// Where a role name starts: right of its point and under the edge, below the pin label, mm.
pub(crate) const ROLE_AT: (f64, f64) = (1.0, 6.5);

/// A cell's graphics, as a list or the pointer shows it alone: its share of the slot's edge first, then the role names
/// under the pins of a multi-point cell and its mark at the centre of the mark band. On a page only the edge is the
/// symbol's ([`super::catalogue::on_page`]): the rest is drawn with its slot ([`crate::plc::draw`]), which knows the other terminals of
/// the channel. Its box is its cell width ([`super::Starter::size`]).
pub(super) fn cell_graphics(key: StarterKey) -> Vec<Primitive> {
    if key == K::Chterm {
        // Its share of the edge, and a lead into the slot, the side its text goes.
        let edge = line((-TERMINAL_WIDTH / 2.0, CELL_TOP), (TERMINAL_WIDTH / 2.0, CELL_TOP));
        return vec![edge, line((0.0, CELL_TOP), (0.0, CELL_TOP - 1.5))];
    }
    let Some((w, points)) = cell_shape(key) else { return Vec::new() };
    let mut g = vec![line((-w / 2.0, CELL_TOP), (w / 2.0, CELL_TOP))];
    if points.len() > 1 {
        g.extend(points.iter().map(|(role, x)| text((x + ROLE_AT.0, CELL_TOP - ROLE_AT.1), ROLE_H, role.word())));
    }
    g.extend(mark(key));
    g
}

/// The mark of cell `key`, about x 0, at the centre of the mark band.
pub(crate) fn mark(key: StarterKey) -> Vec<Primitive> {
    let mut g = Vec::new();
    // The marks: new drawings for ECAD (rules: mm, no arcs).
    let c = CELL_TOP - HEADER_BAND - MARK_BAND / 2.0;
    let into = |dy: f64| poly(&[(-1.5, c + 1.5 + dy), (0.0, c - 1.5 + dy), (1.5, c + 1.5 + dy)], false);
    let out = |dy: f64| poly(&[(-1.5, c - 1.5 + dy), (0.0, c + 1.5 + dy), (1.5, c - 1.5 + dy)], false);
    let tilde = poly(&[(-3.0, c - 2.0), (-1.5, c - 1.0), (0.0, c - 2.0), (1.5, c - 3.0), (3.0, c - 2.0)], false);
    match key {
        K::Chdi => g.push(into(0.0)),
        K::Chdq => g.push(out(0.0)),
        K::Chai => g.extend([into(1.5), tilde]),
        K::Chao => g.extend([out(1.5), tilde]),
        // A small resistor with a slash.
        K::Chrtd => g.extend([rect((-2.0, c - 1.0), (2.0, c + 1.0)), line((-2.5, c - 1.5), (2.5, c + 1.5))]),
        // Two conductors joined at a point: the measuring junction.
        K::Chtc => g.extend([line((-2.5, c + 1.5), (0.0, c - 0.5)), line((2.5, c + 1.5), (0.0, c - 0.5)), line((0.0, c - 0.5), (0.0, c - 1.5))]),
        // A small diamond.
        K::Chiol => g.push(poly(&[(0.0, c + 1.5), (1.5, c), (0.0, c - 1.5), (-1.5, c)], true)),
        K::Coil
        | K::No
        | K::Nc
        | K::Power3
        | K::Mcb1
        | K::Mcb2
        | K::Isolator3
        | K::Mcb3
        | K::Mpcb3
        | K::Overload3
        | K::Ecp2
        | K::Ecp4
        | K::Ecp8
        | K::Ecpfeed
        | K::Ecpchannel
        | K::Ecpreset
        | K::Fuse
        | K::Psu
        | K::Pbno
        | K::Pbnc
        | K::Sel
        | K::Lamp
        | K::Motor3
        | K::Motor1
        | K::Motordc
        | K::Trafo
        | K::TerminalBlock
        | K::TerminalBlockPe
        | K::Di
        | K::Do
        | K::Continuation
        | K::ContinuationFilled
        | K::ContinuationHexagon
        | K::Co
        | K::Swco
        | K::Power1
        | K::Power2
        | K::Power4
        | K::Rcbo2
        | K::Rcd2
        | K::Rcd4
        | K::Ssrin
        | K::Ssrout
        | K::FuseTerminalBlock
        | K::Fusebank4
        | K::Fusebank6
        | K::Fusebank8
        | K::Fusebank10
        | K::Fusebank12
        | K::Prox3
        | K::Floatno
        | K::Floatnc
        | K::Rollerno
        | K::Rollernc
        | K::Interlocknc
        | K::Interlockno
        | K::Valve
        | K::Valve2
        | K::Tc
        | K::Pressureno
        | K::Pressurenc
        | K::Flowno
        | K::Flownc
        | K::Photo3
        | K::Pressuretx
        | K::Flowtx
        | K::Leveltx
        | K::Gastx
        | K::Rtd3
        | K::Heater
        | K::Estop1
        | K::Estop2
        | K::Estop3
        | K::Sel3
        | K::Safetyrelay
        | K::Safetyhead
        | K::Drive3
        | K::Drive1
        | K::Drivectl
        | K::Earth
        | K::Earthpe
        | K::Earthbar5
        | K::Earthbar10
        | K::Earthbar20
        | K::Blackbox
        | K::Psuok1
        | K::Psuok3
        | K::Psu3
        | K::Socket2
        | K::Socket3
        | K::Socket4
        | K::Socket6
        | K::Socket8
        | K::Socket12
        | K::Plug2
        | K::Plug3
        | K::Plug4
        | K::Plug6
        | K::Plug8
        | K::Plug12
        | K::Dsub9s
        | K::Dsub15s
        | K::Dsub25s
        | K::Dsub9p
        | K::Dsub15p
        | K::Dsub25p
        | K::M12s4
        | K::M12s5
        | K::M12s8
        | K::M12p4
        | K::M12p5
        | K::M12p8
        | K::Rj45
        | K::Usba
        | K::Usbb
        | K::Pinpair
        | K::Pins
        | K::Pinp
        | K::Twist
        | K::Screen
        | K::Plccpu
        | K::Plcps
        | K::Plcdi
        | K::Plcdq
        | K::Plcai
        | K::Plcao
        | K::Plcrtd
        | K::Plciol
        | K::TerminalBlock2L1
        | K::TerminalBlock2L2
        | K::TerminalBlock2
        | K::TerminalBlock2BridgedL1
        | K::TerminalBlock2BridgedL2
        | K::TerminalBlock2Bridged
        | K::TerminalBlock3BridgedL1
        | K::TerminalBlock3BridgedL2
        | K::TerminalBlock3BridgedL3
        | K::TerminalBlock3Bridged
        | K::TerminalBlock3L1
        | K::TerminalBlock3L2
        | K::TerminalBlock3L3
        | K::TerminalBlock3
        | K::TerminalBlockLnpeL1
        | K::TerminalBlockLnpeL2
        | K::TerminalBlockLnpeL3
        | K::TerminalBlockLnpe
        | K::TerminalBlockSensorL1
        | K::TerminalBlockSensorL2
        | K::TerminalBlockSensorL3
        | K::TerminalBlockSensor
        | K::TerminalBlockSensor2L1
        | K::TerminalBlockSensor2L2
        | K::TerminalBlockSensor2L3
        | K::TerminalBlockSensor2L4
        | K::TerminalBlockSensor2L5
        | K::TerminalBlockSensor2L6
        | K::TerminalBlockSensor2
        | K::TerminalBlockDisconnect
        | K::TerminalBlockFuse
        | K::Plcim
        | K::Plcpm
        | K::Plccm
        | K::Chterm => {}
    }
    g
}

// Aliases.
