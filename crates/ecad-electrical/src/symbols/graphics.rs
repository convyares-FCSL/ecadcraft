//! The drawn graphics and connection points of every starter, on a 10 mm design grid (a contact 20 mm from point to
//! point). What a starter prints at is [`super::printed`]'s.

use super::*;
use crate::connectors::PIN_REACH;
use ecad_model::Polarity;

pub(super) fn p(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}

pub(super) fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
    Primitive::Line { a: p(a.0, a.1), b: p(b.0, b.1) }
}

pub(super) fn poly(v: &[(f64, f64)], closed: bool) -> Primitive {
    Primitive::Polyline { vertices: v.iter().map(|(x, y)| p(*x, *y)).collect(), closed, bulges: ecad_model::Bulges::STRAIGHT }
}

pub(super) fn rect(a: (f64, f64), b: (f64, f64)) -> Primitive {
    poly(&[(a.0, a.1), (b.0, a.1), (b.0, b.1), (a.0, b.1)], true)
}

fn circle(c: (f64, f64), radius: f64) -> Primitive {
    Primitive::Circle { center: p(c.0, c.1), radius }
}

pub(super) fn text(at: (f64, f64), height: f64, value: &str) -> Primitive {
    Primitive::Text {
        at: p(at.0, at.1),
        height,
        rotation: Radians(0.0),
        value: value.into(),
        halign: Default::default(),
        valign: Default::default(),
        width: None,
    }
}

fn shifted(prims: Vec<Primitive>, dx: f64) -> Vec<Primitive> {
    let m = |q: &Pt| p(q.x + dx, q.y);
    prims
        .into_iter()
        .map(|g| match g {
            Primitive::Line { a, b } => Primitive::Line { a: m(&a), b: m(&b) },
            Primitive::Polyline { vertices, closed, bulges } => Primitive::Polyline { vertices: vertices.iter().map(m).collect(), closed, bulges },
            Primitive::Circle { center, radius } => Primitive::Circle { center: m(&center), radius },
            other @ (Primitive::Arc { .. } | Primitive::Text { .. } | Primitive::Point { .. }) => other,
        })
        .collect()
}

/// A mechanical link drawn dashed (definitions carry no linetype): 1.5 mm dashes, 1 mm gaps.
fn dashed(x0: f64, x1: f64, y: f64) -> Vec<Primitive> {
    let mut out = Vec::new();
    let mut x = x0;
    // At most a few dozen dashes for the widths used here.
    while x < x1 && out.len() < 64 {
        out.push(line((x, y), ((x + 1.5).min(x1), y)));
        x += 2.5;
    }
    out
}

/// A vertical mechanical link drawn dashed, as [`dashed`] along y.
fn dashed_v(x: f64, y0: f64, y1: f64) -> Vec<Primitive> {
    let mut out = Vec::new();
    let mut y = y0;
    while y < y1 && out.len() < 64 {
        out.push(line((x, y), (x, (y + 1.5).min(y1))));
        y += 2.5;
    }
    out
}

/// A closed ellipse of `n` segments (no arcs in definitions).
fn ellipse(c: (f64, f64), rx: f64, ry: f64, n: usize) -> Primitive {
    let v: Vec<(f64, f64)> = (0..n)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / n as f64;
            (c.0 + rx * a.cos(), c.1 + ry * a.sin())
        })
        .collect();
    poly(&v, true)
}

/// A change-over contact, common on top.
fn contact_co() -> Vec<Primitive> {
    vec![
        line((0.0, 10.0), (0.0, 4.0)),
        line((0.0, -10.0), (0.0, -4.0)),
        line((5.0, -10.0), (5.0, -4.0)),
        line((5.0, -4.0), (3.0, -4.0)),
        line((0.0, 4.0), (4.0, -5.5)),
    ]
}

/// A residual-current toroid and release, the release `dx` right of the RCBO's.
fn rcd_release(toroid_x: f64, half_width: f64, dx: f64, link_from: f64) -> Vec<Primitive> {
    let mut g =
        vec![ellipse((toroid_x, -7.0), half_width, 1.5, 12), line((13.0 + dx, -7.0), (16.0 + dx, -7.0)), rect((16.0 + dx, -8.5), (19.0 + dx, -5.5))];
    g.extend(dashed_v(17.5 + dx, -5.5, 0.5));
    g.extend(dashed(link_from, 17.5 + dx, 0.5));
    g
}

/// A key for an interlock switch, at the left of its dashed link.
fn key_mark() -> Vec<Primitive> {
    vec![circle((-12.0, 0.5), 1.0), line((-11.0, 0.5), (-8.0, 0.5)), line((-9.0, 0.5), (-9.0, -0.5))]
}

/// A contact (`make`: NO) operated through a dashed link by a lever ending at `lever_to` with a
/// circle of radius `r` at `mark_y` (float and roller switches).
fn levered(make: bool, lever_to: f64, r: f64, mark_y: f64) -> Vec<Primitive> {
    let x = if make { -8.0 } else { -6.0 };
    let mut g = if make { contact_no() } else { contact_nc() };
    g.extend(if make { dashed(-8.0, -2.0, 0.5) } else { dashed(-6.0, 1.9, 0.5) });
    g.push(line((x, 0.5), (x, lever_to)));
    g.push(circle((x, mark_y), r));
    g
}

/// A contact worked by a quantity: the link to a box with its letter (`P` pressure, `F` flow).
fn worked_by(make: bool, letter: &str) -> Vec<Primitive> {
    let mut g = if make { contact_no() } else { contact_nc() };
    g.extend(if make { dashed(-8.0, -2.0, 0.5) } else { dashed(-8.0, 1.9, 0.5) });
    g.push(rect((-13.0, -2.0), (-8.0, 3.0)));
    g.push(text((-11.5, -1.0), 3.0, letter));
    g
}

/// A transmitter: a converter's box with the letter of what it measures; + at the top, - below, and with three wires the
/// signal beside it.
fn transmitter(letter: &str, three_wires: bool) -> Vec<Primitive> {
    let mut g = vec![
        rect((-10.0, -5.0), (10.0, 5.0)),
        line((-10.0, -5.0), (10.0, 5.0)),
        text((-7.0, 0.5), 3.5, letter),
        line((-5.0, 10.0), (-5.0, 5.0)),
        line((-5.0, -10.0), (-5.0, -5.0)),
    ];
    if three_wires {
        g.push(line((5.0, -10.0), (5.0, -5.0)));
    }
    g
}

/// The upper half of a circle as `n` segments, from (c.x + r, c.y) over the top to (c.x − r, c.y)
/// (a socket's cup, open downwards; no arcs in definitions).
fn half_circle_up(c: (f64, f64), r: f64, n: usize) -> Primitive {
    let v: Vec<(f64, f64)> = (0..=n)
        .map(|k| {
            let a = std::f64::consts::PI * k as f64 / n as f64;
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect();
    poly(&v, false)
}

/// The pin pitch of connector bodies, in millimetres.
const PIN_PITCH: f64 = 5.0;

/// What a connector key names: its pin count and form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Connector {
    Socket(usize),
    Plug(usize),
    DsubSocket(usize),
    DsubPlug(usize),
    M12Socket(usize),
    M12Plug(usize),
    /// A feed-through with `n` pins and a shield point.
    Bulkhead(usize),
}

impl Connector {
    /// The connector body a starter draws; `None` for any other starter.
    fn of(key: StarterKey) -> Option<Connector> {
        Some(match key {
            K::Rj45 => Connector::Bulkhead(8),
            K::Usba => Connector::Bulkhead(4),
            K::Usbb => Connector::Bulkhead(4),
            K::Socket2 => Connector::Socket(2),
            K::Plug2 => Connector::Plug(2),
            K::Socket3 => Connector::Socket(3),
            K::Plug3 => Connector::Plug(3),
            K::Socket4 => Connector::Socket(4),
            K::Plug4 => Connector::Plug(4),
            K::Socket6 => Connector::Socket(6),
            K::Plug6 => Connector::Plug(6),
            K::Socket8 => Connector::Socket(8),
            K::Plug8 => Connector::Plug(8),
            K::Socket12 => Connector::Socket(12),
            K::Plug12 => Connector::Plug(12),
            K::Dsub9s => Connector::DsubSocket(9),
            K::Dsub9p => Connector::DsubPlug(9),
            K::Dsub15s => Connector::DsubSocket(15),
            K::Dsub15p => Connector::DsubPlug(15),
            K::Dsub25s => Connector::DsubSocket(25),
            K::Dsub25p => Connector::DsubPlug(25),
            K::M12s4 => Connector::M12Socket(4),
            K::M12p4 => Connector::M12Plug(4),
            K::M12s5 => Connector::M12Socket(5),
            K::M12p5 => Connector::M12Plug(5),
            K::M12s8 => Connector::M12Socket(8),
            K::M12p8 => Connector::M12Plug(8),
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
            | K::Chdi
            | K::Chdq
            | K::Chai
            | K::Chao
            | K::Chrtd
            | K::Chtc
            | K::Chiol
            | K::Chterm => return None,
        })
    }

    fn pins(self) -> usize {
        match self {
            Connector::Socket(n)
            | Connector::Plug(n)
            | Connector::DsubSocket(n)
            | Connector::DsubPlug(n)
            | Connector::M12Socket(n)
            | Connector::M12Plug(n)
            | Connector::Bulkhead(n) => n,
        }
    }

    /// Whether its pins point up (a socket) or down (a plug); a bulkhead's are at y = 0.
    fn socket(self) -> bool {
        matches!(self, Connector::Socket(_) | Connector::DsubSocket(_) | Connector::M12Socket(_))
    }

    fn graphics(self) -> Vec<Primitive> {
        let n = self.pins();
        let xn = pin_x(n, PIN_PITCH);
        let mut g = Vec::new();
        if let Connector::Bulkhead(_) = self {
            // Rings at every pin and the shield, one point each: a feed-through is one net.
            let xl = pin_x(n + 1, PIN_PITCH);
            g.extend((1..=n + 1).map(|i| circle((pin_x(i, PIN_PITCH), 0.0), 1.5)));
            g.push(rect((-4.0, -4.0), (xl + 4.0, 4.0)));
            g.push(line((-5.0, -5.0), (-5.0, 5.0)));
            g.push(line((xl + 5.0, -5.0), (xl + 5.0, 5.0)));
            return g;
        }
        for i in 1..=n {
            let x = pin_x(i, PIN_PITCH);
            if self.socket() {
                g.push(line((x, 5.0), (x, 1.5)));
                g.push(half_circle_up((x, 0.0), 1.5, 6));
            } else {
                g.push(line((x, -5.0), (x, -1.0)));
                g.push(rect((x - 0.5, -1.0), (x + 0.5, 1.5)));
            }
        }
        g.push(match self {
            Connector::DsubSocket(_) => poly(&[(-3.5, 3.5), (xn + 3.5, 3.5), (xn + 2.5, -2.5), (-2.5, -2.5)], true),
            Connector::DsubPlug(_) => poly(&[(-2.5, 2.5), (xn + 2.5, 2.5), (xn + 3.5, -3.5), (-3.5, -3.5)], true),
            Connector::Socket(_) | Connector::M12Socket(_) => rect((-3.5, -2.5), (xn + 3.5, 3.5)),
            Connector::Plug(_) | Connector::M12Plug(_) | Connector::Bulkhead(_) => rect((-3.5, -3.5), (xn + 3.5, 2.5)),
        });
        match self {
            Connector::M12Socket(_) => g.push(circle((-6.5, 0.5), 2.0)),
            Connector::M12Plug(_) => g.push(circle((-6.5, -0.5), 2.0)),
            Connector::Socket(_) | Connector::Plug(_) | Connector::DsubSocket(_) | Connector::DsubPlug(_) | Connector::Bulkhead(_) => {}
        }
        g
    }

    fn connection_points(self, t: &dyn Fn(&str, f64, f64) -> ConnectionPointDef) -> Vec<ConnectionPointDef> {
        let n = self.pins();
        let y = match self {
            Connector::Bulkhead(_) => 0.0,
            Connector::Socket(_) | Connector::DsubSocket(_) | Connector::M12Socket(_) => 5.0,
            Connector::Plug(_) | Connector::DsubPlug(_) | Connector::M12Plug(_) => -5.0,
        };
        let mut v: Vec<ConnectionPointDef> = (1..=n).map(|i| t(&i.to_string(), pin_x(i, PIN_PITCH), y)).collect();
        if let Connector::Bulkhead(_) = self {
            v.push(t("SH", pin_x(n + 1, PIN_PITCH), 0.0));
        }
        v
    }
}

/// The grid of a PLC slot's terminals, and half a step of it, mm.
const STEP: f64 = crate::plc::points::POINT_PITCH;
const HALF: f64 = STEP / 2.0;

/// A PLC slot body as the slot's power end: on each side that has points, an edge through them, half a step of the grid
/// past the first and the last, and a line at each end of it down (or up) the header band. Its type is the frame's text.
fn slot_body(points: &[(f64, f64)]) -> Vec<Primitive> {
    let mut g = Vec::new();
    for side in [1.0_f64, -1.0] {
        let mut xs: Vec<f64> = points.iter().filter(|(_, y)| y.signum() == side).map(|(x, _)| *x).collect();
        if xs.is_empty() {
            continue;
        }
        xs.sort_by(f64::total_cmp);
        let (lo, hi) = (xs.first().copied().unwrap_or(0.0), xs.last().copied().unwrap_or(0.0));
        let (l, r) = (lo - HALF, hi + HALF);
        let y = 25.0 * side;
        let d = y - HEADER_BAND * side;
        g.push(line((l, y), (r, y)));
        g.extend([l, r].into_iter().map(|x| line((x, y), (x, d))));
    }
    g
}

/// Pin `i`'s x (1-based) in a row of pins or fuses spaced `pitch` apart.
fn pin_x(i: usize, pitch: f64) -> f64 {
    pitch * i.saturating_sub(1) as f64
}

/// A fuse bank of `n` ways.
fn fuse_bank(n: usize) -> Vec<Primitive> {
    let xn = pin_x(n, 10.0);
    let mut g = vec![
        rect((-15.0, -10.0), (xn + 5.0, 15.0)),
        line((-10.0, 20.0), (-10.0, 10.0)),
        line((-10.0, 10.0), (xn, 10.0)),
        line((-10.0, -15.0), (-10.0, -5.0)),
        line((-12.0, -5.0), (-8.0, -5.0)),
    ];
    for i in 1..=n {
        let x = pin_x(i, 10.0);
        g.push(line((x, 10.0), (x, -15.0)));
        g.push(rect((x - 2.0, -3.0), (x + 2.0, 7.0)));
    }
    g
}

/// The distance between two channels of an electronic circuit protector: room for the current each is set to.
const CHANNEL_PITCH: f64 = 10.0;
/// The common line of a protector, inside its frame, that its feed gives to every channel.
const FEED_LINE: f64 = 8.0;

/// Whether symbol `key` of an electronic circuit protector draws its feed.
fn has_feed(key: StarterKey) -> bool {
    matches!(key, K::Ecp2 | K::Ecp4 | K::Ecp8 | K::Ecpfeed)
}

/// One channel of an electronic circuit protector at `x`, from the common line to its output: a circuit-breaker contact,
/// and the electronic trip that measures its current.
fn protector_channel(x: f64) -> Vec<Primitive> {
    vec![
        line((x, FEED_LINE), (x, 5.0)),
        line((x - 0.75, 4.25), (x + 0.75, 5.75)),
        line((x - 0.75, 5.75), (x + 0.75, 4.25)),
        line((x, 0.0), (x - 2.0, 4.5)),
        line((x, 0.0), (x, -2.0)),
        rect((x - 2.5, -6.0), (x + 2.5, -2.0)),
        text((x - 1.7, -4.9), 2.0, "I>"),
        line((x, -6.0), (x, -15.0)),
    ]
}

/// A symbol of an electronic circuit protector, drawn at its printed size: a frame, the feed to a common line, and its
/// channels. Where a part of the device is drawn apart the common line leaves the frame dashed.
fn protector(key: StarterKey) -> Vec<Primitive> {
    if key == K::Ecpreset {
        return vec![rect((-2.5, -2.5), (2.5, 2.5)), text((-0.8, -1.0), 2.0, "R"), line((0.0, 2.5), (0.0, 5.0))];
    }
    let channels = key.protector_channels().unwrap_or_default();
    let first = if has_feed(key) { CHANNEL_PITCH } else { 0.0 };
    let last = first + f64::from(channels.max(1) - 1) * CHANNEL_PITCH;
    let mut g = Vec::new();
    if has_feed(key) {
        // The feed, and the 0 V its electronics take.
        g.extend([line((0.0, 15.0), (0.0, FEED_LINE)), line((0.0, -15.0), (0.0, -7.0)), line((-1.5, -7.0), (1.5, -7.0))]);
    }
    if channels > 0 && has_feed(key) {
        g.push(rect((-5.0, -10.0), (last + 7.5, 11.0)));
        g.push(line((0.0, FEED_LINE), (last, FEED_LINE)));
    } else {
        g.push(rect((-5.0, -10.0), (7.5, 11.0)));
        let (from, to) = if has_feed(key) { (0.0, 10.0) } else { (-7.5, 0.0) };
        g.extend(dashed(from, to, FEED_LINE));
    }
    g.extend((0..channels).flat_map(|i| protector_channel(first + f64::from(i) * CHANNEL_PITCH)));
    g
}

/// Graphics of the sized keys (fuse banks, electronic circuit protectors, connectors).
fn sized_graphics(key: StarterKey) -> Vec<Primitive> {
    if let Some(n) = key.fuse_bank_ways() {
        return fuse_bank(n);
    }
    if key.protector_channels().is_some() {
        return protector(key);
    }
    Connector::of(key).map(Connector::graphics).unwrap_or_default()
}

/// Terminals of the sized keys.
fn sized_connection_points(key: StarterKey, t: &dyn Fn(&str, f64, f64) -> ConnectionPointDef) -> Vec<ConnectionPointDef> {
    if let Some(n) = key.fuse_bank_ways() {
        let on = |polarity, d| ConnectionPointDef { polarity: Some(polarity), ..d };
        let mut v = vec![on(Polarity::Plus, t("L+", -10.0, 20.0)), on(Polarity::Minus, t("M", -10.0, -15.0))];
        v.extend((1..=n).map(|i| t(&i.to_string(), pin_x(i, 10.0), -15.0)));
        return v;
    }
    if let Some(n) = key.protector_channels() {
        let on = |polarity, d| ConnectionPointDef { polarity: Some(polarity), ..d };
        let first = if has_feed(key) { CHANNEL_PITCH } else { 0.0 };
        let mut v = Vec::new();
        if has_feed(key) {
            v.extend([on(Polarity::Plus, t("L+", 0.0, 15.0)), on(Polarity::Minus, t("M", 0.0, -15.0))]);
        }
        if key == K::Ecpreset {
            v.push(t("RST", 0.0, 5.0));
        }
        v.extend((0..n).map(|i| t(&(i + 1).to_string(), first + f64::from(i) * CHANNEL_PITCH, -15.0)));
        return v;
    }
    Connector::of(key).map(|c| c.connection_points(t)).unwrap_or_default()
}

/// A socket pin: its lead from (0, 5) and a cup, open downwards, centre (0, 0).
fn socket_pin() -> Vec<Primitive> {
    vec![line((0.0, 5.0), (0.0, 1.5)), half_circle_up((0.0, 0.0), 1.5, 6)]
}

/// A twisted pair's mark: two cores 5 mm apart (x = ±2.5, running along y) that cross once over 6 mm: an X. The cores
/// under it are drawn broken across its extent, so only the crossing shows ([`crate::cables::cable_marks`]).
fn twist() -> Vec<Primitive> {
    vec![line((-2.5, -3.0), (2.5, 3.0)), line((2.5, -3.0), (-2.5, 3.0))]
}

/// A cable screen's mark: a dashed oval round two cores 5 mm apart (x = ±2.5); the cores run on through it.
fn screen() -> Vec<Primitive> {
    let n = 24;
    let at = |k: usize| {
        let a = std::f64::consts::TAU * k as f64 / n as f64;
        (4.0 * a.cos(), 1.0 * a.sin())
    };
    (0..n).step_by(2).map(|k| line(at(k), at(k + 1))).collect()
}

/// A plug pin: its lead from (0, −5) and the pin.
fn plug_pin() -> Vec<Primitive> {
    vec![line((0.0, -5.0), (0.0, -1.5)), rect((-0.5, -1.5), (0.5, 1.0))]
}

fn contact_no() -> Vec<Primitive> {
    vec![line((0.0, 10.0), (0.0, 4.0)), line((0.0, -10.0), (0.0, -4.0)), line((0.0, -4.0), (-4.0, 5.0))]
}

fn contact_nc() -> Vec<Primitive> {
    vec![line((0.0, 10.0), (0.0, 4.0)), line((0.0, -10.0), (0.0, -4.0)), line((0.0, 4.0), (3.0, 4.0)), line((0.0, -4.0), (4.0, 5.5))]
}

/// Three poles of `pole` at x = -10, 0 and 10, where every three-pole symbol has them.
fn three_poles(pole: fn() -> Vec<Primitive>) -> Vec<Primitive> {
    [-10.0, 0.0, 10.0].into_iter().flat_map(|x| shifted(pole(), x)).collect()
}

/// Three poles of `pole` worked together: joined by a dashed link.
fn three_pole(pole: fn() -> Vec<Primitive>) -> Vec<Primitive> {
    let mut g = three_poles(pole);
    g.extend(dashed(-12.0, 8.0, 0.5));
    g
}

/// A hand operator at the left end of a dashed link: a lever with a grip.
fn hand(at_x: f64) -> Vec<Primitive> {
    vec![line((at_x, 0.5), (at_x - 3.0, 0.5)), line((at_x - 3.0, -2.0), (at_x - 3.0, 3.0))]
}

/// A switch-disconnector's pole: a make contact with the disconnector bar across its fixed end.
fn isolator_pole() -> Vec<Primitive> {
    let mut g = contact_no();
    g.push(line((-1.5, 4.0), (1.5, 4.0)));
    g
}

/// A thermal element in a pole's line: a step out and back, the bimetal (overload relay, motor circuit breaker).
fn thermal(y: f64) -> Vec<Primitive> {
    vec![poly(&[(0.0, y + 2.0), (2.0, y + 2.0), (2.0, y - 2.0), (0.0, y - 2.0)], false)]
}

/// A motor circuit breaker's pole: a breaker pole (the cross is its magnetic trip) with a thermal element below.
fn mpcb_pole() -> Vec<Primitive> {
    let mut g = mcb();
    g.extend(thermal(-7.0));
    g
}

/// An overload relay's pole: a straight line through a thermal element.
fn overload_pole() -> Vec<Primitive> {
    let mut g = vec![line((0.0, 10.0), (0.0, 2.0)), line((0.0, -2.0), (0.0, -10.0))];
    g.extend(thermal(0.0));
    g
}

fn mcb() -> Vec<Primitive> {
    let mut g = contact_no();
    g.push(line((-1.5, 2.5), (1.5, 5.5)));
    g.push(line((-1.5, 5.5), (1.5, 2.5)));
    g
}

fn motor(phase: &str, leads: &[((f64, f64), (f64, f64))]) -> Vec<Primitive> {
    let mut g = vec![circle((0.0, 0.0), 10.0), text((-2.0, -0.5), 5.0, "M"), text((-2.5, -6.0), 3.0, phase)];
    g.extend(leads.iter().map(|(a, b)| line(*a, *b)));
    g.push(poly(&[(20.0, 15.0), (20.0, 0.0), (10.0, 0.0)], false));
    g
}

/// The graphics of starter `key` (`terminal_block_fuse` draws `fuse_terminal_block`'s).
pub(crate) fn graphics_of(key: StarterKey) -> Vec<Primitive> {
    graphics(key)
}

pub(super) fn graphics(key: StarterKey) -> Vec<Primitive> {
    match key {
        // They are drawn at their printed size.
        K::Estop1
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
        | K::Psu3 => super::controls::drawing(key).unwrap_or_default(),
        K::Coil => vec![rect((-6.0, -3.0), (6.0, 3.0)), line((0.0, 3.0), (0.0, 10.0)), line((0.0, -3.0), (0.0, -10.0))],
        K::No => contact_no(),
        K::Nc => contact_nc(),
        K::Power3 => three_pole(contact_no),
        K::Mcb1 => mcb(),
        K::Mcb2 => {
            let mut g = mcb();
            g.extend(shifted(mcb(), 10.0));
            g.extend(dashed(-2.0, 8.0, 0.5));
            g
        }
        K::Fuse => vec![rect((-2.0, -5.0), (2.0, 5.0)), line((0.0, 10.0), (0.0, -10.0))],
        K::Isolator3 => {
            let mut g = three_pole(isolator_pole);
            g.extend(hand(-12.0));
            g
        }
        K::Mcb3 => three_pole(mcb),
        K::Mpcb3 => {
            let mut g = three_pole(mpcb_pole);
            g.extend(hand(-12.0));
            g
        }
        // The thermal elements in one box, the relay's housing.
        K::Overload3 => {
            let mut g = three_poles(overload_pole);
            g.push(rect((-14.0, -4.0), (14.0, 4.0)));
            g
        }
        K::Psu => {
            let mut g = vec![
                rect((-15.0, -10.0), (15.0, 10.0)),
                line((-15.0, -10.0), (15.0, 10.0)),
                text((-13.0, 4.0), 3.5, "~"),
                text((8.0, -8.0), 3.5, "="),
            ];
            for x in [-10.0, 0.0, 10.0] {
                g.push(line((x, 15.0), (x, 10.0)));
            }
            for x in [-5.0, 5.0] {
                g.push(line((x, -15.0), (x, -10.0)));
            }
            g
        }
        K::Pbno => {
            let mut g = contact_no();
            g.extend(dashed(-8.0, -2.0, 0.5));
            g.push(poly(&[(-10.0, 3.0), (-8.0, 3.0), (-8.0, -2.0), (-10.0, -2.0)], false));
            g
        }
        K::Pbnc => {
            let mut g = contact_nc();
            g.extend(dashed(-6.0, 1.9, 0.5));
            g.push(poly(&[(-8.0, 3.0), (-6.0, 3.0), (-6.0, -2.0), (-8.0, -2.0)], false));
            g
        }
        K::Sel => {
            let mut g = contact_no();
            g.extend(dashed(-8.0, -2.0, 0.5));
            g.push(poly(&[(-10.0, 3.0), (-8.0, 3.0), (-8.0, -2.0), (-6.0, -2.0)], false));
            g
        }
        K::Lamp => vec![
            circle((0.0, 0.0), 4.0),
            line((-2.83, -2.83), (2.83, 2.83)),
            line((-2.83, 2.83), (2.83, -2.83)),
            line((0.0, 4.0), (0.0, 10.0)),
            line((0.0, -4.0), (0.0, -10.0)),
        ],
        K::Motor3 => motor("3~", &[((-10.0, 15.0), (-5.0, 8.66)), ((0.0, 15.0), (0.0, 10.0)), ((10.0, 15.0), (5.0, 8.66))]),
        K::Motor1 => motor("1~", &[((-5.0, 15.0), (-5.0, 8.66)), ((5.0, 15.0), (5.0, 8.66))]),
        K::Motordc => motor("=", &[((-5.0, 15.0), (-5.0, 8.66)), ((5.0, 15.0), (5.0, 8.66))]),
        K::Trafo => {
            // Where x = ±5 meets each circle of radius 6 around (0, ±4.5).
            let y = 4.5 + (36.0_f64 - 25.0).sqrt();
            vec![
                circle((0.0, 4.5), 6.0),
                circle((0.0, -4.5), 6.0),
                line((-5.0, 15.0), (-5.0, y)),
                line((5.0, 15.0), (5.0, y)),
                line((-5.0, -15.0), (-5.0, -y)),
                line((5.0, -15.0), (5.0, -y)),
            ]
        }
        K::TerminalBlock => vec![circle((0.0, 0.0), 1.5)],
        // Our own earth mark to the right of the ring.
        K::TerminalBlockPe => {
            vec![circle((0.0, 0.0), 1.5), line((2.5, -1.2), (2.5, 1.2)), line((3.2, -0.8), (3.2, 0.8)), line((3.9, -0.4), (3.9, 0.4))]
        }
        K::Continuation | K::ContinuationFilled | K::ContinuationHexagon => super::arrows::drawn(key.word()).graphics,
        K::Di => vec![rect((-7.5, -2.5), (7.5, 2.5)), text((-2.5, -1.25), 2.5, "DI"), line((0.0, 2.5), (0.0, 10.0))],
        K::Do => vec![rect((-7.5, -2.5), (7.5, 2.5)), text((-2.5, -1.25), 2.5, "DO"), line((0.0, -2.5), (0.0, -10.0))],
        // ---- Contacts and protection.
        K::Co => contact_co(),
        K::Swco => {
            let mut g = contact_co();
            g.extend(dashed(-8.0, 1.5, 0.5));
            g.push(line((-8.0, -2.5), (-8.0, 3.5)));
            g
        }
        K::Power1 => contact_no(),
        K::Power2 => {
            let mut g = contact_no();
            g.extend(shifted(contact_no(), 10.0));
            g.extend(dashed(-2.0, 8.0, 0.5));
            g
        }
        K::Power4 => {
            let mut g = Vec::new();
            for x in [-15.0, -5.0, 5.0, 15.0] {
                g.extend(shifted(contact_no(), x));
            }
            g.extend(dashed(-17.0, 13.0, 0.5));
            g
        }
        K::Rcbo2 | K::Rcd2 => {
            let mut g = if key == K::Rcbo2 { mcb() } else { contact_no() };
            g.extend(shifted(contact_no(), 10.0));
            g.extend(dashed(-2.0, 8.0, 0.5));
            g.extend(rcd_release(5.0, 8.0, 0.0, 8.0));
            g
        }
        K::Rcd4 => {
            let mut g = Vec::new();
            for x in [-10.0, 0.0, 10.0, 20.0] {
                g.extend(shifted(contact_no(), x));
            }
            g.extend(dashed(-12.0, 18.0, 0.5));
            g.extend(rcd_release(5.0, 18.0, 10.0, 18.0));
            g
        }
        K::Ssrin => vec![
            rect((-6.0, -3.0), (6.0, 3.0)),
            line((0.0, 3.0), (0.0, 10.0)),
            line((0.0, -3.0), (0.0, -10.0)),
            poly(&[(-2.0, 1.5), (2.0, 1.5), (0.0, -1.5)], true),
            line((-2.0, -1.5), (2.0, -1.5)),
        ],
        K::Ssrout => {
            let mut g = contact_no();
            g.push(poly(&[(2.0, -1.5), (5.0, -1.5), (3.5, 1.5)], true));
            g
        }
        K::FuseTerminalBlock => vec![rect((-2.0, -5.0), (2.0, 5.0)), line((0.0, 10.0), (0.0, -10.0)), rect((-3.5, -7.5), (3.5, 7.5))],
        // ---- Sensors and field devices.
        K::Prox3 => vec![
            rect((-10.0, -5.0), (10.0, 5.0)),
            poly(&[(-7.0, 0.0), (-5.0, 2.0), (-3.0, 0.0), (-5.0, -2.0)], true),
            line((3.0, 2.5), (3.0, 1.5)),
            line((3.0, -2.5), (3.0, -1.5)),
            line((3.0, -1.5), (1.5, 2.0)),
            line((-5.0, 10.0), (-5.0, 5.0)),
            line((-5.0, -10.0), (-5.0, -5.0)),
            line((5.0, -10.0), (5.0, -5.0)),
        ],
        K::Floatno => levered(true, -4.0, 1.5, -5.5),
        K::Floatnc => levered(false, -4.0, 1.5, -5.5),
        K::Rollerno => levered(true, 3.0, 1.2, 4.2),
        K::Rollernc => levered(false, 3.0, 1.2, 4.2),
        K::Pressureno => worked_by(true, "P"),
        K::Pressurenc => worked_by(false, "P"),
        K::Flowno => worked_by(true, "F"),
        K::Flownc => worked_by(false, "F"),
        K::Photo3 => {
            let mut g = vec![
                rect((-10.0, -5.0), (10.0, 5.0)),
                line((3.0, 2.5), (3.0, 1.5)),
                line((3.0, -2.5), (3.0, -1.5)),
                line((3.0, -1.5), (1.5, 2.0)),
                line((-5.0, 10.0), (-5.0, 5.0)),
                line((-5.0, -10.0), (-5.0, -5.0)),
                line((5.0, -10.0), (5.0, -5.0)),
            ];
            // Two rays of light coming in.
            for y in [0.0, 2.0] {
                g.push(line((-8.0, y + 1.0), (-4.0, y - 1.0)));
                g.push(poly(&[(-5.0, y + 0.1), (-4.0, y - 1.0), (-5.4, y - 0.9)], false));
            }
            g
        }
        K::Pressuretx => transmitter("P", false),
        K::Flowtx => transmitter("F", false),
        K::Leveltx => transmitter("L", false),
        K::Gastx => transmitter("Q", true),
        K::Rtd3 => vec![
            rect((-3.5, -1.5), (3.5, 1.5)),
            poly(&[(-5.0, 10.0), (-5.0, 0.0), (-3.5, 0.0)], false),
            poly(&[(5.0, 10.0), (5.0, 0.0), (3.5, 0.0)], false),
            poly(&[(0.0, 10.0), (0.0, 5.0), (5.0, 5.0)], false),
            circle((5.0, 5.0), 0.33),
            poly(&[(-4.0, -3.5), (-2.5, -3.5), (3.0, 3.5)], false),
        ],
        K::Interlocknc => {
            let mut g = contact_nc();
            g.extend(dashed(-8.0, 1.9, 0.5));
            g.push(circle((-4.0, 0.5), 1.5));
            g.push(line((-5.0, 0.5), (-3.0, 0.5)));
            g.push(poly(&[(-3.6, 1.1), (-3.0, 0.5), (-3.6, -0.1)], false));
            g.extend(key_mark());
            g
        }
        K::Interlockno => {
            let mut g = contact_no();
            g.extend(dashed(-8.0, -2.0, 0.5));
            g.extend(key_mark());
            g
        }
        K::Valve => vec![
            rect((-6.0, -3.0), (6.0, 3.0)),
            line((0.0, 3.0), (0.0, 10.0)),
            line((0.0, -3.0), (0.0, -10.0)),
            line((6.0, 0.0), (8.0, 0.0)),
            poly(&[(8.0, 3.0), (14.0, -3.0), (14.0, 3.0), (8.0, -3.0)], true),
        ],
        K::Valve2 => vec![
            rect((-16.0, -3.0), (-4.0, 3.0)),
            rect((4.0, -3.0), (16.0, 3.0)),
            line((-10.0, 3.0), (-10.0, 10.0)),
            line((-10.0, -3.0), (-10.0, -10.0)),
            line((10.0, 3.0), (10.0, 10.0)),
            line((10.0, -3.0), (10.0, -10.0)),
            poly(&[(-3.0, 3.0), (3.0, -3.0), (3.0, 3.0), (-3.0, -3.0)], true),
            line((-4.0, 0.0), (-3.0, 0.0)),
            line((3.0, 0.0), (4.0, 0.0)),
        ],
        K::Tc => vec![
            poly(&[(-5.0, 10.0), (-5.0, 0.0), (0.0, -5.0)], false),
            poly(&[(5.0, 10.0), (5.0, 0.0), (0.0, -5.0)], false),
            line((5.5, 9.0), (5.5, 0.5)),
            circle((0.0, -5.0), 0.5),
            circle((0.0, -5.0), 0.33),
            circle((0.0, -5.0), 0.17),
        ],
        K::Heater => vec![
            rect((-2.5, -6.0), (2.5, 6.0)),
            line((-2.5, -3.0), (2.5, -3.0)),
            line((-2.5, 0.0), (2.5, 0.0)),
            line((-2.5, 3.0), (2.5, 3.0)),
            line((0.0, 6.0), (0.0, 10.0)),
            line((0.0, -6.0), (0.0, -10.0)),
        ],
        // ---- PLC slot bodies.
        K::Plcps => slot_body(&[(-STEP, 25.0), (0.0, 25.0), (STEP, 25.0), (-HALF, -25.0), (HALF, -25.0)]),
        K::Plccm => slot_body(&[(-HALF, -25.0), (HALF, -25.0)]),
        K::Plccpu | K::Plcdi | K::Plcdq | K::Plcai | K::Plcao | K::Plcrtd | K::Plciol | K::Plcim | K::Plcpm => {
            slot_body(&[(-HALF, 25.0), (HALF, 25.0)])
        }
        k @ (K::Chdi | K::Chdq | K::Chai | K::Chao | K::Chrtd | K::Chtc | K::Chiol | K::Chterm) => cell_graphics(k),
        // ---- Connector pins: a cup and a pin, no body.
        K::Pinpair => {
            let mut g = socket_pin();
            g.extend(plug_pin());
            g
        }
        K::Pins => socket_pin(),
        K::Pinp => plug_pin(),
        K::Twist => twist(),
        K::Screen => screen(),
        K::Ecp2
        | K::Ecp4
        | K::Ecp8
        | K::Ecpfeed
        | K::Ecpchannel
        | K::Ecpreset
        | K::Fusebank4
        | K::Fusebank6
        | K::Fusebank8
        | K::Fusebank10
        | K::Fusebank12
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
        | K::TerminalBlockFuse => crate::terminal_strips::terminal_blocks::graphics(key).unwrap_or_else(|| sized_graphics(key)),
    }
}

pub(super) fn connection_points(key: StarterKey) -> Vec<ConnectionPointDef> {
    let t = |k: &str, x: f64, y: f64| ConnectionPointDef {
        key: PointKey::def(k),
        label: ecad_model::PointLabel::new(k).ok(),
        at: p(x, y),
        accepts: Default::default(),
        polarity: None,
        role: None,
    };
    let side = |k: PointKey, x: f64, y: f64| ConnectionPointDef {
        label: ecad_model::PointLabel::new(&k.to_string()).ok(),
        key: k,
        at: p(x, y),
        accepts: Default::default(),
        polarity: None,
        role: None,
    };
    let plus = |k: &str, x: f64, y: f64| ConnectionPointDef { polarity: Some(Polarity::Plus), ..t(k, x, y) };
    let minus = |k: &str, x: f64, y: f64| ConnectionPointDef { polarity: Some(Polarity::Minus), ..t(k, x, y) };
    match key {
        K::Estop1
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
        | K::Psu3 => super::controls::points(key).unwrap_or_default(),
        K::Coil => vec![plus("A1", 0.0, 10.0), minus("A2", 0.0, -10.0)],
        K::No | K::Pbno | K::Sel | K::Floatno | K::Rollerno | K::Interlockno | K::Pressureno | K::Flowno => {
            vec![t("13", 0.0, 10.0), t("14", 0.0, -10.0)]
        }
        K::Nc | K::Pbnc | K::Floatnc | K::Rollernc | K::Interlocknc | K::Pressurenc | K::Flownc => vec![t("11", 0.0, 10.0), t("12", 0.0, -10.0)],
        K::Power1 | K::Mcb1 | K::Fuse => vec![t("1", 0.0, 10.0), t("2", 0.0, -10.0)],
        K::Power2 | K::Mcb2 => vec![t("1", 0.0, 10.0), t("2", 0.0, -10.0), t("3", 10.0, 10.0), t("4", 10.0, -10.0)],
        K::Power3 | K::Isolator3 | K::Mcb3 | K::Mpcb3 | K::Overload3 => {
            vec![t("1", -10.0, 10.0), t("2", -10.0, -10.0), t("3", 0.0, 10.0), t("4", 0.0, -10.0), t("5", 10.0, 10.0), t("6", 10.0, -10.0)]
        }
        K::Psu => {
            vec![t("L", -10.0, 15.0), t("N", 0.0, 15.0), t("PE", 10.0, 15.0), plus("+", -5.0, -15.0), minus("-", 5.0, -15.0)]
        }
        K::Lamp => vec![plus("X1", 0.0, 10.0), minus("X2", 0.0, -10.0)],
        K::Motor3 => vec![t("U1", -10.0, 15.0), t("V1", 0.0, 15.0), t("W1", 10.0, 15.0), t("PE", 20.0, 15.0)],
        K::Motor1 => vec![t("U1", -5.0, 15.0), t("U2", 5.0, 15.0), t("PE", 20.0, 15.0)],
        K::Motordc => vec![t("A1", -5.0, 15.0), t("A2", 5.0, 15.0), t("PE", 20.0, 15.0)],
        K::Trafo => vec![t("1U1", -5.0, 15.0), t("1U2", 5.0, 15.0), t("2U1", -5.0, -15.0), t("2U2", 5.0, -15.0)],
        K::TerminalBlock | K::TerminalBlockPe => vec![t("1", 0.0, 0.0)],
        // No label: a continuation shows no connection point name. Its tail and its tip are two places to land one point:
        // a wire runs into the tail of an arrow that points away from it, and onto the tip of one that points at it.
        K::Continuation | K::ContinuationFilled | K::ContinuationHexagon => super::arrows::drawn(key.word()).connection_points,
        // A channel symbol's point is keyed by its role; the label is what it shows.
        K::Di => vec![ConnectionPointDef {
            key: PointKey::Role(ecad_model::ChannelRole::In),
            label: Some(ecad_model::text!(ecad_model::PointLabel, "I0.0")),
            at: p(0.0, 10.0),
            accepts: Default::default(),
            polarity: None,
            role: None,
        }],
        K::Do => vec![ConnectionPointDef {
            key: PointKey::Role(ecad_model::ChannelRole::Out),
            label: Some(ecad_model::text!(ecad_model::PointLabel, "Q0.0")),
            at: p(0.0, -10.0),
            accepts: Default::default(),
            polarity: None,
            role: None,
        }],
        // ---- Contacts: definition order is common, NC, NO.
        K::Co | K::Swco => vec![t("11", 0.0, 10.0), t("12", 5.0, -10.0), t("14", 0.0, -10.0)],
        K::Power4 => vec![
            t("1", -15.0, 10.0),
            t("2", -15.0, -10.0),
            t("3", -5.0, 10.0),
            t("4", -5.0, -10.0),
            t("5", 5.0, 10.0),
            t("6", 5.0, -10.0),
            t("7", 15.0, 10.0),
            t("8", 15.0, -10.0),
        ],
        K::Rcbo2 | K::Rcd2 => vec![t("1", 0.0, 10.0), t("2", 0.0, -10.0), t("N1", 10.0, 10.0), t("N2", 10.0, -10.0)],
        K::Rcd4 => vec![
            t("1", -10.0, 10.0),
            t("2", -10.0, -10.0),
            t("3", 0.0, 10.0),
            t("4", 0.0, -10.0),
            t("5", 10.0, 10.0),
            t("6", 10.0, -10.0),
            t("N1", 20.0, 10.0),
            t("N2", 20.0, -10.0),
        ],
        // Drawn as a diode from A1 to A2.
        K::Ssrin => vec![plus("A1", 0.0, 10.0), minus("A2", 0.0, -10.0)],
        K::Ssrout | K::FuseTerminalBlock | K::Heater => vec![t("1", 0.0, 10.0), t("2", 0.0, -10.0)],
        // ---- Sensors: IEC 60947-5-2's numbers (1 supply +, 3 supply −, 4 output).
        K::Pressuretx | K::Flowtx | K::Leveltx => vec![plus("+", -5.0, 10.0), minus("-", -5.0, -10.0)],
        K::Gastx => vec![plus("+", -5.0, 10.0), minus("-", -5.0, -10.0), t("S", 5.0, -10.0)],
        K::Rtd3 => vec![t("1", -5.0, 10.0), t("2", 0.0, 10.0), t("3", 5.0, 10.0)],
        K::Prox3 | K::Photo3 => vec![plus("1", -5.0, 10.0), minus("3", -5.0, -10.0), t("4", 5.0, -10.0)],
        K::Valve => vec![plus("A1", 0.0, 10.0), minus("A2", 0.0, -10.0)],
        K::Valve2 => vec![plus("A1", -10.0, 10.0), minus("A2", -10.0, -10.0), plus("B1", 10.0, 10.0), minus("B2", 10.0, -10.0)],
        // The signs of a signal, not of a supply.
        K::Tc => vec![t("+", -5.0, 10.0), t("-", 5.0, 10.0)],
        // ---- PLC slot bodies.
        K::Plcps => vec![t("L", -STEP, 25.0), t("N", 0.0, 25.0), t("PE", STEP, 25.0), plus("L+", -HALF, -25.0), minus("M", HALF, -25.0)],
        K::Plccpu | K::Plcdi | K::Plcdq | K::Plcai | K::Plcao | K::Plcrtd | K::Plciol => {
            vec![plus("L+", -HALF, 25.0), minus("M", HALF, 25.0)]
        }
        // ---- PLC head, power and communication modules.
        K::Plcim | K::Plcpm => vec![plus("L+", -HALF, 25.0), minus("M", HALF, 25.0)],
        K::Plccm => vec![t("P1", -HALF, -25.0), t("P2", HALF, -25.0)],
        // A cell's points are keyed by role; the pin is the
        // label given when it joins a slot.
        k @ (K::Chdi | K::Chdq | K::Chai | K::Chao | K::Chrtd | K::Chtc | K::Chiol) => cell_shape(k)
            .map(|(_, pts)| {
                pts.iter()
                    .map(|(role, x)| ConnectionPointDef {
                        key: PointKey::Role(*role),
                        label: ecad_model::PointLabel::new(role.word()).ok(),
                        at: p(*x, 5.0),
                        accepts: Default::default(),
                        polarity: role.polarity(),
                        role: None,
                    })
                    .collect()
            })
            .unwrap_or_default(),
        // Its label is the terminal's printed text, given when it joins a slot.
        K::Chterm => vec![t("1", 0.0, 5.0)],
        // ---- A pin's definition keys are its side keys.
        K::Pinpair => vec![side(SOCKET_KEY, 0.0, PIN_REACH), side(PLUG_KEY, 0.0, -PIN_REACH)],
        K::Pins => vec![side(SOCKET_KEY, 0.0, PIN_REACH)],
        K::Pinp => vec![side(PLUG_KEY, 0.0, -PIN_REACH)],
        // A cable mark has no connection points: it never touches a net.
        K::Twist | K::Screen => Vec::new(),
        K::Ecp2
        | K::Ecp4
        | K::Ecp8
        | K::Ecpfeed
        | K::Ecpchannel
        | K::Ecpreset
        | K::Fusebank4
        | K::Fusebank6
        | K::Fusebank8
        | K::Fusebank10
        | K::Fusebank12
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
        | K::TerminalBlockFuse => crate::terminal_strips::terminal_blocks::connection_points(key).unwrap_or_else(|| sized_connection_points(key, &t)),
    }
}

/// The local bounding box of a definition's graphics and terminals (text counted at its insertion
/// point and height). `(0,0)`–`(0,0)` for an empty definition.
pub fn bounds(d: &Definition) -> (Pt, Pt) {
    let mut lo = p(f64::INFINITY, f64::INFINITY);
    let mut hi = p(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut add = |q: Pt| {
        if q.is_finite() {
            lo = p(lo.x.min(q.x), lo.y.min(q.y));
            hi = p(hi.x.max(q.x), hi.y.max(q.y));
        }
    };
    for g in &d.graphics {
        match &g.shape {
            Primitive::Line { a, b } => {
                add(*a);
                add(*b);
            }
            Primitive::Polyline { vertices, .. } => vertices.iter().for_each(|v| add(*v)),
            Primitive::Circle { center, radius } | Primitive::Arc { center, radius, .. } => {
                add(p(center.x - radius, center.y - radius));
                add(p(center.x + radius, center.y + radius));
            }
            Primitive::Text { at, height, value, .. } => {
                add(*at);
                add(p(at.x + height * 0.8 * value.chars().count() as f64, at.y + height));
            }
            Primitive::Point { at } => add(*at),
        }
    }
    for t in &d.connection_points {
        add(t.at);
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return (p(0.0, 0.0), p(0.0, 0.0));
    }
    (lo, hi)
}

/// The point grid of the builder, the default of `symbol.point_grid`.
pub const POINT_GRID_MM: f64 = 5.0;

/// Whether placed copy `rep` shows an older version than its lineage's newest.
pub fn update_available(doc: &Document, rep: ecad_model::RepresentationId) -> Option<(DefinitionId, u64, u64)> {
    let r = doc.representations().get(&rep)?;
    let (d, _) = crate::devices::tags::rep_definition(doc, r)?;
    let o = d.origin.as_ref().filter(|o| o.library == PROJECT_SYMBOLS)?;
    let n = newest(doc, o.definition)?;
    (n.seq > o.library_seq).then_some((n.id, o.library_seq, n.seq))
}

/// A connector side's word in the connector tool's prompts.
pub fn side_word(side: Side) -> &'static str {
    match side {
        Side::Socket => "Socket",
        Side::Plug => "Plug",
        Side::Both => "Both",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `dashed` draws the original line pattern, and `dashed_v` is the same
    /// pattern along y.
    #[test]
    fn dashed_links_are_unchanged_and_the_vertical_one_matches() {
        let ends = |g: &[Primitive]| {
            g.iter()
                .map(|x| match x {
                    Primitive::Line { a, b } => (a.x, a.y, b.x, b.y),
                    Primitive::Polyline { .. }
                    | Primitive::Arc { .. }
                    | Primitive::Circle { .. }
                    | Primitive::Text { .. }
                    | Primitive::Point { .. } => {
                        panic!("a dash is a line")
                    }
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(ends(&dashed(-2.0, 8.0, 0.5)), [(-2.0, 0.5, -0.5, 0.5), (0.5, 0.5, 2.0, 0.5), (3.0, 0.5, 4.5, 0.5), (5.5, 0.5, 7.0, 0.5)]);
        assert_eq!(ends(&dashed(-6.0, 1.9, 0.5)).last(), Some(&(1.5, 0.5, 1.9, 0.5)));
        for (a, b, at) in [(-5.5, 0.5, 17.5), (-6.0, 1.9, 0.0), (0.0, 10.0, 3.0)] {
            let h: Vec<_> = ends(&dashed(a, b, at)).into_iter().map(|(x0, _, x1, _)| (at, x0, at, x1)).collect();
            assert_eq!(ends(&dashed_v(at, a, b)), h);
        }
    }
}
