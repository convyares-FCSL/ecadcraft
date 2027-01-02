//! Text anchors of a starter.

use super::*;

/// What a text anchor is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextRole {
    Tag,
    Description,
    Rating,
    /// The rating of a fuse bank's fuse, by its label (`rating.<n>`).
    RatingOf(String),
    /// A slot body's caption (`-N01 slot 2`), under the body.
    Caption,
    /// A channel cell's channel number, address and description.
    ChannelNo,
    Address,
    ChannelText,
}

/// Horizontal alignment of text at its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Centre,
    Right,
}

/// Vertical alignment of text at its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    Bottom,
    Middle,
    Top,
}

/// The first place the text placement tries for one text of a symbol, in the symbol's local frame (it rotates
/// and mirrors with the symbol); `rotation` in degrees.
#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    pub role: TextRole,
    pub at: Pt,
    pub h: HAlign,
    pub v: VAlign,
    pub rotation: f64,
}

/// The gap between a symbol's box and its text, and one line's step, in millimetres.
/// Geometry of the anchor rule, not a text size: the text styles decide sizes.
pub(crate) const ANCHOR_GAP: f64 = 2.0;
const ANCHOR_LINE: f64 = 4.0;

/// Where a symbol drawn from `s` shows its device's texts: text slots at the anchors of its tag, description and ratings, as a
/// project's symbol shows only the texts it has slots for.
pub fn slots(s: &Starter) -> Vec<ecad_model::TextSlot> {
    use ecad_model::{SlotText, TextHAlign, TextVAlign};
    let point = |label: &str| {
        let points = &s.definition().ok()?.connection_points;
        points.iter().find(|p| p.label.as_deref() == Some(label)).map(|p| SlotText::PointRating(p.key.to_string()))
    };
    let slot = |a: Anchor| {
        let text = match &a.role {
            TextRole::Tag => SlotText::Tag,
            TextRole::Description => SlotText::Description,
            TextRole::Rating => SlotText::Rating,
            TextRole::RatingOf(label) => point(label)?,
            TextRole::Caption | TextRole::ChannelNo | TextRole::Address | TextRole::ChannelText => return None,
        };
        let h = match a.h {
            HAlign::Left => TextHAlign::Left,
            HAlign::Centre => TextHAlign::Center,
            HAlign::Right => TextHAlign::Right,
        };
        let v = match a.v {
            VAlign::Bottom => TextVAlign::Bottom,
            VAlign::Middle => TextVAlign::Middle,
            VAlign::Top => TextVAlign::Top,
        };
        Some(ecad_model::TextSlot { text, at: a.at, h, v, rotation: ecad_model::geometry::units::Degrees(a.rotation).into() })
    };
    anchors(s).into_iter().filter_map(slot).collect()
}

/// The text anchors of `s`: the default rule from its box, with the overrides of
/// fuse banks, RCBO and RCDs, slot bodies and connectors. A tagless symbol has none.
///
/// # Semantics
/// Default rule, box (lo, hi), mid = (lo.y + hi.y)/2: Tag at (lo.x − 2, mid), right, middle;
/// Description at (lo.x − 2, mid − 4), right, top; Rating at (hi.x + 2, mid), left, middle.
pub fn anchors(s: &Starter) -> Vec<Anchor> {
    if s.kind == Kind::Tagless {
        return Vec::new();
    }
    let Ok(d) = s.definition() else { return Vec::new() };
    let (lo, hi) = bounds(d);
    let mid = (lo.y + hi.y) / 2.0;
    let a = |role: TextRole, x: f64, y: f64, h: HAlign, v: VAlign| Anchor { role, at: p(x, y), h, v, rotation: 0.0 };
    let tag = a(TextRole::Tag, lo.x - ANCHOR_GAP, mid, HAlign::Right, VAlign::Middle);
    let description = a(TextRole::Description, lo.x - ANCHOR_GAP, mid - ANCHOR_LINE, HAlign::Right, VAlign::Top);
    let rating = a(TextRole::Rating, hi.x + ANCHOR_GAP, mid, HAlign::Left, VAlign::Middle);
    let mut out = match s.key {
        // Breakers carry their rating by the tag.
        K::Rcbo2 | K::Rcd | K::Rcd2 | K::Rcd4 => vec![
            tag,
            a(TextRole::Rating, lo.x - ANCHOR_GAP, mid - ANCHOR_LINE, HAlign::Right, VAlign::Top),
            a(TextRole::Description, lo.x - ANCHOR_GAP, mid - 2.0 * ANCHOR_LINE, HAlign::Right, VAlign::Top),
        ],
        // A channel cell's texts in the cell's frame.
        K::Chdi | K::Chdq | K::Chai | K::Chao | K::Chrtd | K::Chtc | K::Chiol => {
            let h = cell_shape(s.key).map_or(5.0, |(w, _)| w / 2.0);
            vec![
                tag,
                // The mark band's top line, and outside the frame.
                a(TextRole::ChannelNo, -h + 1.0, CELL_TOP - HEADER_BAND - 1.0, HAlign::Left, VAlign::Top),
                a(TextRole::Address, 0.0, CELL_TOP - HEADER_BAND - 1.0, HAlign::Centre, VAlign::Top),
                Anchor {
                    role: TextRole::ChannelText,
                    at: p(0.0, CELL_TOP - FRAME_DEPTH - OUTSIDE_GAP),
                    h: HAlign::Right,
                    v: VAlign::Middle,
                    rotation: 90.0,
                },
            ]
        }
        // Its texts are its slot's frame's.
        K::Chterm => vec![tag],
        // Slot bodies: the tag above, the description inside under the header.
        // And the caption under the body.
        K::Plccpu | K::Plcps | K::Plcdi | K::Plcdq | K::Plcai | K::Plcao | K::Plcrtd | K::Plciol | K::Plcim | K::Plcpm | K::Plccm => vec![
            a(TextRole::Tag, lo.x, hi.y + ANCHOR_GAP, HAlign::Left, VAlign::Bottom),
            a(TextRole::Description, -13.0, 12.0, HAlign::Left, VAlign::Top),
            rating,
            a(TextRole::Caption, lo.x, lo.y - ANCHOR_GAP, HAlign::Left, VAlign::Top),
        ],
        // A pin shows its half's tag only, beside it.
        K::Pinpair | K::Pins | K::Pinp => vec![a(TextRole::Tag, -2.5, 0.0, HAlign::Right, VAlign::Middle)],
        // A cable mark shows no text.
        K::Twist | K::Screen | K::Screenstart | K::Screenmiddle | K::Screenend | K::Screenearth => Vec::new(),
        K::Socket2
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
        | K::Outlet
        | K::Rj45one
        | K::Usbaone
        | K::Usbbone
        | K::Usbcone
        | K::Usbc
        | K::Sloutlet => vec![tag, description],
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
        | K::CoilOnDelay
        | K::CoilOffDelay
        | K::NoOnDelay
        | K::NcOnDelay
        | K::NoOffDelay
        | K::NcOffDelay
        | K::CoOnDelay
        | K::CoOffDelay
        | K::CoilPulse
        | K::CoilLatching
        | K::CoilAc
        | K::CoilSet
        | K::CoilReset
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
        | K::Estop
        | K::Latchno
        | K::Latchnc
        | K::Latchnonc
        | K::Selnc
        | K::Selnonc
        | K::Keyno
        | K::Keynonc
        | K::Sel3back
        | K::Sel3back2
        | K::Power
        | K::Otripnc
        | K::Otripno
        | K::Mcb1n
        | K::Mccb
        | K::Isolator
        | K::Isolatorfuse
        | K::Ups
        | K::Battery
        | K::Dcdc
        | K::Trafoct
        | K::Trafo3
        | K::Trafotap
        | K::Filter1
        | K::Filter3
        | K::Motor6
        | K::Fan1
        | K::Fan3
        | K::Horn
        | K::Buzzer
        | K::Beacon
        | K::Prox2
        | K::Photo4
        | K::Lightemitter
        | K::Lightreceiver
        | K::Rtd2
        | K::Rtd4
        | K::Temptx
        | K::Tempno
        | K::Tempnc
        | K::Resistor
        | K::Diode
        | K::Varistor
        | K::Capacitor
        | K::Capacitorpol
        | K::Potentiometer
        | K::Inductor
        | K::Bridge
        | K::Rc
        | K::Surge
        | K::Led
        | K::Ammeter
        | K::Voltmeter
        | K::Hourmeter
        | K::Ct
        | K::Earthfe
        | K::Frame
        | K::Ptc
        | K::Earthbar
        | K::Netswitch
        | K::Slsupply
        | K::Slbusbar
        | K::Sltrafo
        | K::Slgenerator
        | K::Slchangeover
        | K::Slsurge
        | K::Slisolator
        | K::Slisolatorfuse
        | K::Slfuse
        | K::Slmcb
        | K::Slmccb
        | K::Slrcd
        | K::Slrcbo
        | K::Slmpcb
        | K::Slcontactor
        | K::Sloverload
        | K::Slstarter
        | K::Slreversing
        | K::Slstardelta
        | K::Slsoftstarter
        | K::Sldrive
        | K::Slmotor
        | K::Slheater
        | K::Slpsu
        | K::Slups
        | K::Slload
        | K::Slct
        | K::Slmeter
        | K::Sldevice => vec![tag, description, rating],
    };
    if is_fuse_bank(s) {
        for (t, key) in d.connection_points.iter().filter_map(|t| Some((t, t.key.as_def().filter(|k| ecad_model::naming::words::is_digits(k))?))) {
            out.push(Anchor {
                role: TextRole::RatingOf(key.to_string()),
                at: p(t.at.x + 3.0, -8.0),
                h: HAlign::Left,
                v: VAlign::Middle,
                rotation: 90.0,
            });
        }
    }
    out
}

/// Where a starter's tag and its connection point labels go when a symbol stores no place of its own: an anchor
/// around the symbol (the tag) and around each point (a label), in the symbol's own frame. `None` keeps the automatic
/// placement: a tag block takes the first free place beside its symbol, a label sits beside its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DefaultPlaces {
    pub tag: Option<ecad_model::Compass8>,
    pub label: Option<ecad_model::Compass8>,
    /// A fuse terminal's rating (its position's): to the left of the symbol, at mid-height.
    pub rating: Option<ecad_model::Compass8>,
}

/// The default places of `s`'s texts: a terminal block's tag to its left at mid-height, clear of the wire through it,
/// and its label to its right; a fuse terminal's rating to its left, with the tag above it (left of the symbol's top
/// corner). Every other starter places its texts automatically.
pub fn default_places(s: &Starter) -> DefaultPlaces {
    use ecad_model::Compass8;
    if !matches!(s.kind, Kind::TerminalBlock) {
        return DefaultPlaces::default();
    }
    let fuse = s.key == StarterKey::TerminalBlockFuse;
    let tag = if fuse { Compass8::Nw } else { Compass8::W };
    DefaultPlaces { tag: Some(tag), label: Some(Compass8::E), rating: fuse.then_some(Compass8::W) }
}
