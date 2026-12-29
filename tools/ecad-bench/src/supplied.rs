//! [`crate::Variant::Supplied`]: the lean project of a tier with circuits to sum, so the power timings ([`crate::power`])
//! have sources that feed something.
//!
//! # Semantics
//! - The base is the **lean** project of the tier, unchanged.
//! - For each page there is one supply on top: a breaker on L1, which the incoming supply feeds, a 24 V power supply behind
//!   it, and [`BREAKERS`] breakers on its 24 V, each with a load whose current is typed. The loads give back to its 0 V.
//! - Each supply is in an enclosure of its own whose heat transfer and ambient are typed.
//! - The devices and their wires are in the project and on no page: the power timings read no drawing.
//! - Deterministic: every ID comes from a fixed seed. The result's `nets` and `continuations` are those of the lean base.

use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::default_potential_id;
use ecad_model::document::book::Place;
use ecad_model::document::project::DesignationEntry;
use ecad_model::geometry::units::{Amps, Celsius, Volts, Watts};
use ecad_model::objects::devices::{Breaker, Load, PowerSupply, Protection, Psu};
use ecad_model::objects::panel::{Size2, Size3};
use ecad_model::objects::power::{EnclosureHeat, HeatTransfer};
use ecad_model::{
    Author, ConductorId, ConnectionPoint, ConnectionPointId, Device, DeviceId, DeviceType, Enclosure, EnclosureId, IdAllocator, ListTag, Location,
    LocationId, NetId, Op, PointRole, Wire, WireId,
};

use crate::generate::{Generated, SEED, Tier, Variant, generate};

/// The breakers on the 24 V of each supply, each with a load.
pub const BREAKERS: usize = 8;
const IN: Option<PointRole> = Some(PointRole::Supply);
const OUT: Option<PointRole> = Some(PointRole::Output);

/// The ops of one supply.
struct Supplied<'a> {
    ids: &'a mut IdAllocator,
    at: LocationId,
    ops: Vec<Op>,
}

impl Supplied<'_> {
    /// A device, with a point for each of `points`.
    fn device<const N: usize>(&mut self, device_type: DeviceType, points: [(&str, Option<PointRole>); N]) -> Result<[ConnectionPointId; N], String> {
        let id: DeviceId = self.ids.fresh();
        let mut device = Device { device_type, location: Place::manual(Some(self.at)), ..Device::default() };
        device.datasheet.power.heat_loss = Some(Watts(3.0));
        self.ops.push(Op::CreateDevice { id, device });
        let on = points.map(|_| self.ids.fresh());
        for ((label, role), point) in points.into_iter().zip(on) {
            let connection_point = ConnectionPoint {
                owner: id.into(),
                label: Some(label.parse().map_err(|e| format!("point {label}: {e}"))?),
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
            self.ops.push(Op::AddConnectionPoint { id: point, connection_point });
        }
        Ok(on)
    }

    fn breaker(&mut self, amps: f64) -> Result<[ConnectionPointId; 2], String> {
        let mcb = Breaker { rated_current: Some(Amps(amps)), ..Breaker::default() };
        self.device(DeviceType::Protection(Protection::Mcb(mcb)), [("1", IN), ("2", OUT)])
    }

    fn wire(&mut self, a: ConnectionPointId, b: ConnectionPointId, on: Option<&str>) {
        let (id, net, conductor): (WireId, NetId, ConductorId) = (self.ids.fresh(), self.ids.fresh(), self.ids.fresh());
        let wire = Wire { potential: on.map(default_potential_id), ..Wire::new(net, conductor, a, b) };
        self.ops.push(Op::CreateWire { id, wire });
    }
}

/// Supply number `n`, in an enclosure of its own.
fn supply(ids: &mut IdAllocator, n: usize) -> Result<Vec<Op>, String> {
    let at: LocationId = ids.fresh();
    let location = Location::new(at, ListTag::new(&format!("+CAB{n}")).map_err(|e| e.to_string())?);
    let mut enclosure = Enclosure::new(at, Size3::new(800.0, 1200.0, 300.0), Size2::new(730.0, 1130.0));
    enclosure.heat = Some(EnclosureHeat { ambient: Some(Celsius(30.0)), transfer: Some(HeatTransfer::Typed(5.5)), ..EnclosureHeat::default() });
    let id: EnclosureId = ids.fresh();
    let mut s = Supplied { ids, at, ops: vec![Op::AddDesignation(DesignationEntry::Location(location)), Op::CreateEnclosure { id, enclosure }] };
    let [line] = s.device(DeviceType::General, [("1", None)])?;
    let main = s.breaker(10.0)?;
    let psu = Psu { output_current: Some(Amps(20.0)), input_current: Some(Amps(4.0)), ..Psu::default() };
    let [supplied, plus, minus] = s.device(DeviceType::PowerSupply(PowerSupply::Psu(psu)), [("L", IN), ("+", OUT), ("-", OUT)])?;
    s.wire(line, main[0], Some("L1"));
    s.wire(main[1], supplied, None);
    let (mut from, mut back) = (plus, minus);
    for i in 0..BREAKERS {
        let q = s.breaker(2.0)?;
        let load = Load { rated_current: Some(Amps(0.25 + (i % 4) as f64 / 8.0)), ..Load::default() };
        let [x1, x2] = s.device(DeviceType::Load(load), [("X1", None), ("X2", None)])?;
        s.wire(from, q[0], Some("24V"));
        s.wire(q[1], x1, None);
        s.wire(back, x2, Some("0V"));
        (from, back) = (q[0], x2);
    }
    Ok(s.ops)
}

/// Generate the project of `tier` with a supply for each page.
///
/// # Errors
/// The lean base fails to generate, or the project refuses a supply.
pub fn generate_supplied(tier: Tier) -> Result<Generated, String> {
    let mut g = generate(tier, Variant::Lean)?;
    let before = g.ledger.document().settings().clone();
    let mut after = before.clone();
    for row in &mut after.wiring.potentials {
        match row.name.as_str() {
            "24V" => row.supply = Some(Supply::Dc { nominal: Volts(24.0) }),
            "L1" => row.supply = Some(Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None }),
            _ => {}
        }
    }
    g.ledger.commit(Author::User, "Supplies", vec![Op::SetProjectSettings { before, after }]).map_err(|e| e.to_string())?;
    let mut ids = IdAllocator::seeded(SEED.rotate_left(16));
    for n in 1..=tier.pages {
        let ops = supply(&mut ids, n)?;
        g.ledger.commit(Author::User, "Supply", ops).map_err(|e| format!("supply {n}: {e}"))?;
    }
    g.variant = Variant::Supplied;
    Ok(g)
}
