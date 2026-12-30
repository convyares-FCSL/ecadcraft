//! [`crate::Variant::Tried`]: the lean project of a tier with circuits that work, for the simulation's timings ([`crate::simulation`]).
//!
//! # Semantics
//! - The base is the **lean** project of the tier, unchanged. Nothing says what its devices are, so they let nothing through; they and their
//!   wires are in the circuit that is tried all the same.
//! - A 24 V power supply for every [`PAGES_OF_A_SUPPLY`] pages, behind a breaker on the incoming 230 V. Its 24 V has a name of its own,
//!   which leads to the other pages by arrows, and all the supplies share one 0 V.
//! - On each page a breaker, and behind it [`RELAYS`] relays. Each is started and stopped by two buttons, holds itself with a contact, and
//!   lights a lamp with another. The buttons that start are tagged as [`start_button`] says.
//! - [`CHATTERING`] relays with a break contact of their own in the way to their coil, one on each of the first pages, each behind a
//!   breaker of its own ([`chattering_breaker`]), so that as many as are wanted chatter.
//! - Everything is drawn with the built-in symbols, arrows and lines, as a person draws it.
//! - Deterministic: every ID comes from a fixed seed. The result's `nets` and `continuations` are those of the lean base.

use ecad_electrical::continuations::ArrowSymbol;
use ecad_electrical::devices::placing::{Target, plan_place};
use ecad_electrical::devices::tags::TagHigh;
use ecad_electrical::symbols::StarterKey as K;
use ecad_electrical::symbols::catalogue::starter;
use ecad_electrical::wires::placing::plan_tagless;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, default_potential_id};
use ecad_model::geometry::units::{Amps, Current, RatedVoltage, Volts, Watts};
use ecad_model::naming::tag::{Entry, Given, TagState};
use ecad_model::objects::devices::{Breaker, Control, Indicator, Operator, PowerSupply, Protection, Psu, Switching, TripCurve};
use ecad_model::{
    Aid, Author, Color, ConnectionPointId, DeviceId, DeviceType, IdAllocator, Ledger, Op, PageId, Placement, Pt, Route, RouteEnd, RouteId, Style,
};

use crate::generate::{Generated, SEED, Tier, Variant, generate};

/// The pages that one power supply feeds.
pub const PAGES_OF_A_SUPPLY: usize = 10;
/// The relays on each page that are started and stopped by buttons.
pub const RELAYS: usize = 2;
/// The relays that chatter while their breakers are on.
pub const CHATTERING: usize = 20;

/// The tag of the button that starts relay `n` of the project, counted from 0.
pub fn start_button(n: usize) -> String {
    format!("-SA{}", n + 1)
}

/// The tag of relay `n` of the project, counted from 0.
pub fn relay(n: usize) -> String {
    format!("-KA{}", n + 1)
}

/// The tag of the breaker before chattering relay `n`, counted from 0.
pub fn chattering_breaker(n: usize) -> String {
    format!("-QC{}", n + 1)
}

/// The tag of chattering relay `n`, counted from 0.
pub fn chattering_relay(n: usize) -> String {
    format!("-KC{}", n + 1)
}

/// The project being drawn, at one page.
struct Drawing<'a> {
    ledger: &'a mut Ledger,
    ids: IdAllocator,
    high: TagHigh,
    style: Style,
    page: PageId,
    /// How many symbols and arrows the page has of these circuits.
    count: usize,
    /// The lines of the page, drawn when it is complete.
    lines: Vec<Op>,
}

impl Drawing<'_> {
    fn turn_to(&mut self, page: PageId) {
        (self.page, self.count) = (page, 0);
    }

    /// The next free place under what the lean project has on the page.
    fn next_place(&mut self) -> Placement {
        let (row, column) = (self.count / 16, self.count % 16);
        self.count += 1;
        Placement { origin: Pt::new(20.0 + 25.0 * column as f64, -200.0 - 50.0 * row as f64), ..Placement::default() }
    }

    fn commit(&mut self, ops: Vec<Op>) -> Result<(), String> {
        self.ledger.commit(Author::User, "Circuit", ops).map(drop).map_err(|e| e.to_string())
    }

    /// Symbol `key` as `target`, a device that `is` this: the device and the points of the symbol, in the order it has them.
    fn symbol(&mut self, key: K, target: Target, is: Option<DeviceType>) -> Result<(DeviceId, Vec<ConnectionPointId>), String> {
        let at = self.next_place();
        let plan = plan_place(self.ledger, &mut self.ids, &mut self.high, self.page, self.style.clone(), starter(key), at, target);
        let plan = plan.map_err(|e| format!("{key:?}: {e}"))?;
        self.commit(plan.ops)?;
        if let Some(device_type) = is {
            let before = self.ledger.document().devices().get(&plan.component).cloned().ok_or("the placed device is missing")?;
            let after = ecad_model::Device { device_type, ..before.clone() };
            self.commit(vec![Op::ModifyDevice { id: plan.component, before, after }])?;
        }
        Ok((plan.component, plan.connection_points.into_iter().map(|(_, _, point)| point).collect()))
    }

    /// A device tagged `tag`, with its two points.
    fn device(&mut self, key: K, tag: String, is: Option<DeviceType>) -> Result<(DeviceId, [ConnectionPointId; 2]), String> {
        let target = Target::New(Some(Entry::Tag(Given::new(tag, TagState::Fixed))));
        let (device, points) = self.symbol(key, target, is)?;
        Ok((device, two(&points)?))
    }

    /// A contact of `device`, with its two points.
    fn contact(&mut self, key: K, device: DeviceId) -> Result<[ConnectionPointId; 2], String> {
        two(&self.symbol(key, Target::Join(device), None)?.1)
    }

    fn breaker(&mut self, tag: String, amps: f64) -> Result<[ConnectionPointId; 2], String> {
        let mcb = Breaker { rated_current: Some(Amps(amps)), curve: Some(TripCurve::C), ..Breaker::default() };
        Ok(self.device(K::Mcb1, tag, Some(DeviceType::Protection(Protection::Mcb(mcb))))?.1)
    }

    /// A relay for 24 V DC, with the points of its coil.
    fn relay(&mut self, tag: String) -> Result<(DeviceId, [ConnectionPointId; 2]), String> {
        let control = Control { voltage: volts(24.0, Current::Dc), power: Some(Watts(1.0)) };
        self.device(K::Coil, tag, Some(DeviceType::Switching(Switching { operator: Operator::Coil(control), ..Switching::default() })))
    }

    /// A line between two points of the page.
    fn line(&mut self, a: ConnectionPointId, b: ConnectionPointId) -> Result<(), String> {
        let doc = self.ledger.document();
        let at = |t| connection_point_position(doc, self.page, t).ok_or("a point is not drawn on its page");
        let route = Route::new(self.page, vec![at(a)?, at(b)?], [RouteEnd::Point(a), RouteEnd::Point(b)]);
        let id: RouteId = self.ids.fresh();
        self.lines.push(Op::AddRoute { id, route });
        Ok(())
    }

    /// An arrow of potential `name`, with its line to `to`.
    fn arrow(&mut self, name: &str, to: ConnectionPointId) -> Result<(), String> {
        let at = self.next_place();
        let name = name.parse().map_err(|e| format!("arrow {name}: {e}"))?;
        let aid = Aid::Continuation { name: Some(name), caption: None, direction: None, link: None };
        let symbol = ArrowSymbol::Starter(starter(K::Continuation));
        let plan = plan_tagless(self.ledger.document(), &mut self.ids, self.page, self.style.clone(), symbol, at, aid).map_err(|e| e.to_string())?;
        self.commit(plan.ops)?;
        self.line(plan.connection_point, to)
    }

    /// Draws the lines of the page.
    fn finish_page(&mut self) -> Result<(), String> {
        let lines = std::mem::take(&mut self.lines);
        self.commit(lines)
    }

    /// Power supply `n`, which makes the 24 V called `plus`.
    fn supply(&mut self, n: usize, plus: &str) -> Result<(), String> {
        let main = self.breaker(format!("-QM{n}"), 10.0)?;
        let psu = Psu { input: volts(230.0, Current::Ac), output: volts(24.0, Current::Dc), output_current: Some(Amps(20.0)), ..Psu::default() };
        let target = Target::New(Some(Entry::Tag(Given::new(format!("-TB{n}"), TagState::Fixed))));
        let (device, _) = self.symbol(K::Psu, target, Some(DeviceType::PowerSupply(PowerSupply::Psu(psu))))?;
        let doc = self.ledger.document();
        let point = |label: &str| {
            let found = doc.connection_points_of(device).find(|(_, p)| p.label.as_deref() == Some(label));
            found.map(|(t, _)| t).ok_or_else(|| format!("the power supply has no point {label}"))
        };
        let [line, neutral, positive, zero] = [point("L")?, point("N")?, point("+")?, point("-")?];
        self.arrow("L1", main[0])?;
        self.line(main[1], line)?;
        self.arrow("N", neutral)?;
        self.arrow(plus, positive)?;
        self.arrow("0V", zero)
    }

    /// The relays of page `n`, counted from 0, on the 24 V called `plus`.
    fn relays(&mut self, n: usize, plus: &str) -> Result<(), String> {
        let breaker = self.breaker(format!("-QA{}", n + 1), 4.0)?;
        self.arrow(plus, breaker[0])?;
        // Where the 24 V behind the breaker and the 0 V go on from.
        let (mut from, mut back) = (breaker[1], None);
        for i in (0..RELAYS).map(|i| n * RELAYS + i) {
            let (_, stop) = self.device(K::Pbnc, format!("-SB{}", i + 1), None)?;
            let (_, start) = self.device(K::Pbno, start_button(i), None)?;
            let (relay, coil) = self.relay(relay(i))?;
            let holds = self.contact(K::No, relay)?;
            let lights = self.contact(K::No, relay)?;
            let lamp = Indicator { rated_voltage: volts(24.0, Current::Dc), power: Some(Watts(0.5)), ..Indicator::default() };
            let (_, lamp) = self.device(K::Lamp, format!("-PA{}", i + 1), Some(DeviceType::Indicator(lamp)))?;
            for (a, b) in [
                (from, stop[0]),
                (stop[1], start[0]),
                (start[1], coil[0]),
                (start[0], holds[0]),
                (holds[1], start[1]),
                (stop[0], lights[0]),
                (lights[1], lamp[0]),
                (coil[1], lamp[1]),
            ] {
                self.line(a, b)?;
            }
            match back {
                Some(back) => self.line(back, coil[1])?,
                None => self.arrow("0V", coil[1])?,
            }
            (from, back) = (lights[0], Some(lamp[1]));
        }
        Ok(())
    }

    /// Chattering relay `n`, on the 24 V called `plus`.
    fn chatters(&mut self, n: usize, plus: &str) -> Result<(), String> {
        let breaker = self.breaker(chattering_breaker(n), 2.0)?;
        let (relay, coil) = self.relay(chattering_relay(n))?;
        let breaks = self.contact(K::Nc, relay)?;
        self.arrow(plus, breaker[0])?;
        self.line(breaker[1], breaks[0])?;
        self.line(breaks[1], coil[0])?;
        self.arrow("0V", coil[1])
    }
}

fn two(points: &[ConnectionPointId]) -> Result<[ConnectionPointId; 2], String> {
    <[ConnectionPointId; 2]>::try_from(points).map_err(|_| format!("{} points in place of two", points.len()))
}

fn volts(volts: f64, current: Current) -> Option<RatedVoltage> {
    Some(RatedVoltage { volts: Volts(volts), current })
}

/// What the 24 V of power supply `n` is called.
fn plus(n: usize) -> String {
    format!("24V{n}")
}

/// Generate the project of `tier` with circuits that work.
///
/// # Errors
/// The lean base fails to generate, or the project refuses a symbol or a line.
pub fn generate_tried(tier: Tier) -> Result<Generated, String> {
    let mut g = generate(tier, Variant::Lean)?;
    let before = g.ledger.document().settings().clone();
    let mut after = before.clone();
    let table = &mut after.wiring.potentials;
    let like = table.iter().find(|row| row.name.as_str() == "24V").cloned().ok_or("the potentials table has no 24V")?;
    for row in table.iter_mut() {
        match row.name.as_str() {
            "L1" => row.supply = Some(Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None }),
            "0V" => row.kind = Some(PotentialKind::Dc0V),
            _ => {}
        }
    }
    for n in 1..=tier.pages.div_ceil(PAGES_OF_A_SUPPLY) {
        let name = plus(n);
        table.push(PotentialDef {
            id: default_potential_id(&name),
            name: name.parse().map_err(|e| format!("potential {name}: {e}"))?,
            prefix: None,
            kind: Some(PotentialKind::DcPlus),
            supply: Some(Supply::Dc { nominal: Volts(24.0) }),
            ..like.clone()
        });
    }
    g.ledger.commit(Author::User, "Potentials", vec![Op::SetProjectSettings { before, after }]).map_err(|e| e.to_string())?;
    let layer = g.ledger.document().layers().iter().find(|(_, l)| l.name == "0").map(|(id, _)| *id).ok_or("the project has no layer 0")?;
    let style = Style { layer, color: Color::ByLayer, linetype: ecad_model::text!(ecad_model::LinetypeName, "ByLayer"), lineweight: -1 };
    let first = *g.pages.first().ok_or("the project has no page")?;
    let ids = IdAllocator::seeded(SEED.rotate_left(24));
    let mut d = Drawing { ledger: &mut g.ledger, ids, high: TagHigh::default(), style, page: first, count: 0, lines: Vec::new() };
    for (n, page) in g.pages.iter().enumerate() {
        d.turn_to(*page);
        let supply = n / PAGES_OF_A_SUPPLY + 1;
        if n % PAGES_OF_A_SUPPLY == 0 {
            d.supply(supply, &plus(supply))?;
        }
        d.relays(n, &plus(supply))?;
        // On fewer pages than relays that chatter, several share one.
        for i in (n..CHATTERING).step_by(tier.pages) {
            d.chatters(i, &plus(supply))?;
        }
        d.finish_page()?;
    }
    g.variant = Variant::Tried;
    Ok(g)
}
