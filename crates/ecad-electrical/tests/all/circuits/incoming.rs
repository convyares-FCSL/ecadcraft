//! What the wires above the first breakers carry (docs/user/circuits.md, "Current from Power").

use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::load_tree;
use ecad_model::geometry::units::Amps;
use ecad_model::objects::devices::{Breaker, Load, Protection};
use ecad_model::{ConductorId, ConnectionPoint, ConnectionPointId, Device, DeviceId, DeviceType, Document, NetId, Wire, WireId};

/// A document of breakers, each with a lamp of its own, other devices, and wires on net 1 (device, point, to device, point).
#[derive(Default)]
struct Board {
    doc: Document,
    points: u128,
    wires: u128,
}

impl Board {
    fn point(&mut self, device: u128, label: &str) -> ConnectionPointId {
        let known = self.doc.connection_points_of(DeviceId(device)).find(|(_, p)| p.label.as_deref() == Some(label)).map(|(t, _)| t);
        known.unwrap_or_else(|| {
            self.points += 1;
            let t = ConnectionPointId(self.points);
            let role = ecad_electrical::symbols::seeds_role(self.doc.devices().get(&DeviceId(device)).map(|d| &d.device_type), label, None);
            let point = ConnectionPoint {
                owner: DeviceId(device).into(),
                label: Some(label.parse().unwrap()),
                key: None,
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role,
            };
            self.doc.edit_parts(|p| {
                p.connection_points.insert(t, point);
            });
            t
        })
    }

    fn device(&mut self, id: u128, device_type: DeviceType) {
        self.doc.edit_parts(|p| {
            p.devices.insert(DeviceId(id), Device { device_type, ..Device::default() });
        });
    }

    fn wire(&mut self, net: u128, from: (u128, &str), to: (u128, &str)) -> WireId {
        let (a, b) = (self.point(from.0, from.1), self.point(to.0, to.1));
        self.wires += 1;
        let w = WireId(self.wires);
        self.doc.edit_parts(|p| {
            p.wires.insert(w, Wire::new(NetId(net), ConductorId(w.0), a, b));
        });
        w
    }

    /// Breaker `id` with a lamp of `amps` past it.
    fn breaker(&mut self, id: u128, amps: f64) {
        self.device(id, DeviceType::Protection(Protection::Mcb(Breaker::default())));
        self.device(id + 100, DeviceType::Load(Load { rated_current: Some(Amps(amps)), ..Load::default() }));
        self.wire(id, (id, "2"), (id + 100, "X1"));
    }

    /// What wire `w` carries: the current, whether that is all of it, and whether it is its net's.
    fn carries(&self, w: WireId) -> (f64, bool, bool) {
        let loads = NetLoads::of(&self.doc, &load_tree::tree(&self.doc));
        let l = loads.wire(&self.doc, w).unwrap_or_else(|| panic!("{w:?} carries nothing"));
        (l.amps, l.whole, l.all_of.is_some())
    }
}

/// A feed from the incoming device 1 looped to the breakers 11, 12 and 13 of 4, 2 and 1 A: 7 A, then 3 A, then 1 A.
#[test]
fn a_feed_looped_to_breakers_carries_what_is_past_each() {
    let mut b = Board::default();
    b.device(1, DeviceType::General);
    [(11, 4.0), (12, 2.0), (13, 1.0)].into_iter().for_each(|(q, amps)| b.breaker(q, amps));
    let feed = b.wire(1, (1, "L"), (11, "1"));
    let next = b.wire(1, (11, "1"), (12, "1"));
    let last = b.wire(1, (12, "1"), (13, "1"));
    assert_eq!([feed, next, last].map(|w| b.carries(w)), [(7.0, true, false), (3.0, true, false), (1.0, true, false)]);

    // With another place the supply can come in, at the far end, the way is not known: each reads all of it, never less.
    b.device(2, DeviceType::General);
    b.wire(1, (13, "1"), (2, "L"));
    assert_eq!([feed, next, last].map(|w| b.carries(w).0), [7.0; 3]);
    assert!(b.carries(last).2, "and says so");
}

/// A meter in series is not followed: what feeds it and a breaker reads the breaker's 4 A as `at least`, for the 2 A past the
/// meter are not in it. Past the meter all is known.
#[test]
fn what_goes_on_past_a_device_not_followed_is_said() {
    let mut b = Board::default();
    b.device(1, DeviceType::General);
    b.device(3, DeviceType::General);
    b.breaker(11, 4.0);
    b.breaker(12, 2.0);
    let feed = b.wire(1, (1, "L"), (11, "1"));
    b.wire(1, (11, "1"), (3, "IN"));
    let past = b.wire(2, (3, "OUT"), (12, "1"));
    assert_eq!(b.carries(feed).0, 4.0);
    assert!(!b.carries(feed).1, "at least");
    assert_eq!(b.carries(past), (2.0, true, false));
}
