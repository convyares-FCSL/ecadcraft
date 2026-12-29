//! The slots of a PLC and the sensors with a switched output, read from their drawing.

use ecad_electrical::circuits::simulation::model::{Card, Feed, Figures, Input, Load, Part, Rated, Thing};
use ecad_electrical::circuits::simulation::page::{Channel, Index, Laid, offers};
use ecad_electrical::circuits::simulation::run::{Act, Run};
use ecad_model::objects::devices::{Output, Sensor};
use ecad_model::objects::plc::{ChannelGroup, DigitalSignal, PlcType, Signal, SystemKind};
use ecad_model::objects::slot_terminals::{SlotTerminals, SupplyGroup};

use super::*;

const OUT: Signal = Signal::DigitalOut(DigitalSignal::Dc24v);
const IN: Signal = Signal::DigitalIn(DigitalSignal::Dc24v);

/// A slot with these groups of channels, fed with 24 V DC and taking 2.4 W.
pub(crate) fn card(groups: &[(Signal, u16)]) -> PlcSlot {
    let groups = groups.iter().map(|(signal, count)| ChannelGroup::new(signal.clone(), *count)).collect();
    PlcSlot { supply: volts(24.0, Current::Dc), power: Some(Watts(2.4)), ..PlcSlot::new(PlcType::Mixed, groups) }
}

fn as_card(d: &Tried) -> &Card {
    let Some(Kind::Card(card)) = &d.kind else { panic!("{:?}", d.kind) };
    card
}

/// An output as [`Tested::ways`] says it.
fn output(ends: &str, channel: u32) -> (String, bool, Moves, bool) {
    way(ends, false, Moves::Channel(channel), false)
}

#[test]
fn each_channel_is_fed_by_its_group_and_goes_back_by_its_common() {
    let mut b = Board::new();
    let rows = "1;signal;0\n2;signal;1\n3;signal;2\n4;signal;3\nM1;common;2\nM2;common;3\nA+;supply in;0;A\nB+;supply in;1;B\nC+;supply in;2-3;C";
    let a = b.slot("-A1", card(&[(OUT, 2), (IN, 1), (Signal::DigitalIn(DigitalSignal::Ac230v), 1)]), rows);
    b.channels(1, a);
    let t = Tested::of(b);
    let d = t.one(a);
    assert_eq!(t.ways(d), [output("A+-1", 0), output("B+-2", 1)]);
    let input = |channel, ends: [&'static str; 2], volts, dc| Input {
        channel,
        ends: ends.map(|l| t.at((a, l))),
        rated: Rated { volts: Some(volts), dc: Some(dc), amps: None },
    };
    let want = Card { feed: None, inputs: vec![input(2, ["3", "M1"], 24.0, true), input(3, ["4", "M2"], 230.0, false)], ..Card::default() };
    assert_eq!(as_card(d), &want, "nothing says on which of three supplies its electronics are");
    assert!(d.unknown.is_empty(), "{:?}", d.unknown);
    assert!(!t.joined(t.at((a, "A+")), t.at((a, "B+"))) && !t.joined(t.at((a, "M1")), t.at((a, "M2"))));
}

#[test]
fn a_card_on_two_pages_is_one_and_counts_from_its_first_channel() {
    let mut b = Board::new();
    let rows = "1;signal;0\n2;signal;1\nM;common;0-1\nL+;supply in;0-1;A\nV;supply out;1";
    let first = Some(ecad_model::objects::plc::FirstNumber::One);
    let a = b.slot("-A1", PlcSlot { first_channel: first, ..card(&[(OUT, 1)]) }, rows);
    b.channels(1, a);
    b.set(a, |t| {
        let DeviceType::PlcSlot(m) = t else { panic!("a slot") };
        m.groups[0].count = 2;
    });
    b.channels(2, a);
    b.arrow_to(1, "24V", (a, "L+"));
    b.arrow_to(1, "0V", (a, "M"));
    let t = Tested::of(b);
    let pages: std::collections::BTreeSet<PageId> = t.doc.representations_of(ecad_model::Subject::Device(a)).map(|(_, r)| r.page).collect();
    assert_eq!(pages.len(), 2);
    let d = t.one(a);
    assert_eq!(t.ways(d), [output("L+-1", 1), output("L+-2", 2)]);
    let ends = ["L+", "M"].map(|l| t.at((a, l)));
    assert_eq!(as_card(d).feed, Some(Feed { ends, rated: Rated { volts: Some(24.0), dc: Some(true), amps: Some(2.4 / 24.0) } }));
    assert!(t.joined(ends[0], t.at((a, "V"))), "a supply out gives the supply of its channel");
}

#[test]
fn a_channel_is_told_on_the_page_that_draws_it() {
    let mut b = Board::new();
    let rows = "1;signal;0\n2;signal;1\nM;common;0-1\nL+;supply in;0-1;A";
    let a = b.slot("-A1", card(&[(OUT, 1), (IN, 1)]), rows);
    b.channels(1, a);
    // The output comes back to the input.
    b.wire(1, &[(a, "1"), (a, "2")]);
    b.arrow_to(1, "24V", (a, "L+"));
    b.arrow_to(1, "0V", (a, "M"));
    b.dc_24v();
    let t = Tested::of(b);
    let mut run = Run::new(t.read.circuit.clone(), Figures::default());
    let part = Part(t.read.devices_of(a)[0]);
    let laid = Laid::of(&t.doc, &t.read, &Index::of(&t.doc, &t.read), PageId(1), &[]);
    let told = |run: &Run| {
        let channels: Vec<Channel> = laid.symbols(run).into_iter().filter(|s| s.part == part).flat_map(|s| s.channels).collect();
        assert!(channels.iter().all(|c| c.text.is_none()), "a digital one has its dot and no value: {channels:?}");
        channels.iter().map(|c| (c.number, c.output, c.on, c.forced)).collect::<Vec<_>>()
    };
    let said = |run: &Run, thing| offers(run, thing, &Default::default()).iter().map(|o| (o.to_string(), o.on_click)).collect::<Vec<_>>();
    let (output, input) = (Thing::Output(part, 0), Thing::Input(part, 1));
    run.advance(20);
    assert_eq!(told(&run), [(0, true, false, false), (1, false, false, false)]);
    assert_eq!(said(&run, output), [("Set to 1".to_string(), true)]);
    assert_eq!(said(&run, input), [("Force to 1".to_string(), false), ("Force to 0".to_string(), false)], "a click hides no mistake");
    // The place of each on the page leads back to it.
    for symbol in laid.symbols(&run).iter().filter(|s| s.part == part) {
        for channel in &symbol.channels {
            assert_eq!(laid.part_of(symbol.rep, channel.at), Some(if channel.output { output } else { input }));
        }
    }

    run.act(offers(&run, output, &Default::default())[0].act).unwrap();
    run.advance(20);
    assert_eq!(told(&run), [(0, true, true, false), (1, false, true, false)]);
    assert_eq!(said(&run, output), [("Set to 0".to_string(), true)]);
    run.act(Act::Force { device: part, channel: 1, value: Some(false) }).unwrap();
    assert_eq!(told(&run), [(0, true, true, false), (1, false, false, true)]);
    assert_eq!(said(&run, input), [("Stop forcing".to_string(), true), ("Force to 1".to_string(), false)]);
}

#[test]
fn a_channel_is_shown_at_its_own_point_and_never_at_a_common_or_a_supply() {
    let mut b = Board::new();
    // The body draws L+ and M, and each slot has one channel on a symbol of its own.
    let slots = [(K::Plcdq, OUT), (K::Plcdi, IN)].map(|(k, signal)| {
        let c = b.place(1, k);
        b.set(c, |t| *t = DeviceType::PlcSlot(card(&[(signal, 1)])));
        b.channels(1, c);
        c
    });
    let t = Tested::of(b);
    let laid = Laid::of(&t.doc, &t.read, &Index::of(&t.doc, &t.read), PageId(1), &[]);
    let symbols = laid.symbols(&Run::new(t.read.circuit.clone(), Figures::default()));
    for c in slots {
        let part = Part(t.read.devices_of(c)[0]);
        let of: Vec<_> = symbols.iter().filter(|s| s.part == part).collect();
        let channels: Vec<&Channel> = of.iter().flat_map(|s| &s.channels).collect();
        let (point, _) = t.doc.connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some("1")).unwrap();
        let own = ecad_model::connectivity::derive::connection_point_position(&t.doc, PageId(1), point).unwrap();
        assert!(of.len() == 2 && matches!(channels[..], [one] if one.at.near(own, 1e-6)), "{of:?}");
    }
}

#[test]
fn a_relay_output_goes_from_the_common_of_its_contact() {
    let relay = Signal::DigitalOut(DigitalSignal::Relay);
    let mut b = Board::new();
    let known = b.slot("-A1", card(&[(relay.clone(), 2)]), "1;signal;0\n2;signal;1\nC;common;0-1\nL+;supply in;0-1;A");
    let unknown = b.slot("-A2", card(&[(relay, 1)]), "");
    b.channels(1, known);
    b.channels(1, unknown);
    let t = Tested::of(b);
    assert_eq!(t.ways(t.one(known)), [output("C-1", 0), output("C-2", 1)]);
    assert_eq!(as_card(t.one(known)).feed, None, "its common feeds its contacts and is no return");
    assert_eq!((t.one(unknown).ways.len(), t.one(unknown).unknown.as_slice()), (0, [Unknown::Channel(0)].as_slice()));
}

#[test]
fn one_supply_and_one_return_need_no_groups_and_two_supplies_do() {
    let mut b = Board::new();
    // Bodies with L+ and M, and no terminals said.
    let [dq, di] = [(K::Plcdq, OUT), (K::Plcdi, IN)].map(|(k, signal)| {
        let c = b.place(1, k);
        b.set(c, |t| *t = DeviceType::PlcSlot(card(&[(signal, 1)])));
        b.channels(1, c);
        c
    });
    let rows = "1;signal;0\n2;signal;1\nA+;supply in\nB+;supply in\nM1;common;0";
    let two = b.slot("-A9", card(&[(OUT, 1), (IN, 1)]), rows);
    b.channels(1, two);
    let t = Tested::of(b);
    assert_eq!(t.ways(t.one(dq)), [output("L+-1", 0)]);
    assert_eq!(as_card(t.one(di)).inputs[0].ends, ["1", "M"].map(|l| t.at((di, l))));
    let d = t.one(two);
    assert_eq!((d.ways.len(), as_card(d).inputs.len(), d.unknown.as_slice()), (0, 0, [Unknown::Channel(0), Unknown::Channel(1)].as_slice()));
}

#[test]
fn a_supply_out_that_is_not_fed_says_which_channel_it_is_for() {
    let first = Some(ecad_model::objects::plc::FirstNumber::One);
    let rows = "1;signal;0\n2;supply out;0\nM;common;0\nA+;supply in\nB+;supply in";
    let mut b = Board::new();
    let a = b.slot("-A1", PlcSlot { first_channel: first, ..card(&[(IN, 1)]) }, rows);
    b.channels(1, a);
    let t = Tested::of(b);
    assert_eq!((as_card(t.one(a)).inputs.len(), t.one(a).unknown.as_slice()), (1, [Unknown::Channel(1)].as_slice()));
}

#[test]
fn what_is_not_known_is_said_with_what_follows_and_where_to_say_it() {
    use Unknown::*;
    for (unknown, parts) in [
        (Kind, ["what it does in a circuit", "lets nothing through", "built-in symbol"]),
        (Contact, ["open and which closed at rest", "let nothing through", "built-in contact symbols"]),
        (Channel(7), ["channel 7", "does nothing", "Set terminals"]),
        (Rating, ["most current", "never trips", "rated current"]),
        (Volts, ["rated voltage", "works at any voltage", "Type the voltage"]),
        (Amps, ["current it draws", "too low", "its power"]),
        (Output, ["what voltage it gives", "gives none", "output voltage"]),
        (Time, ["Its time", "1 s", "Type its time"]),
        (Signal, ["what its signal carries", "no value is given", "Pt100"]),
        (Points, ["which of its points", "gives nothing", "+ and -"]),
    ] {
        let said = unknown.to_string();
        assert!(parts.iter().all(|part| said.contains(part)) && said.contains("not known") && !said.contains("  "), "{said}");
    }
}

#[test]
fn a_group_without_terminals_is_fed_through_the_rail() {
    let mut b = Board::new();
    let node = b.place(1, K::Plccpu);
    let node = match &b.doc().devices()[&node].device_type {
        DeviceType::PlcSlot(m) => m.node,
        _ => None,
    };
    let node = node.unwrap_or_else(|| {
        let id = DeviceId(700);
        b.commit(vec![Op::CreateDevice {
            id,
            device: ecad_model::Device { device_type: DeviceType::PlcNode(Default::default()), ..Default::default() },
        }]);
        id
    });
    let on = |n: u16, groups: &[(Signal, u16)]| PlcSlot { node: Some(node), slot_number: Some(n), ..card(groups) };
    let feeds = b.slot("-A3", on(3, &[(OUT, 1)]), "1;signal;0\nL+;supply in;0;24V");
    let fed = b.slot("-A4", on(4, &[(OUT, 1)]), "1;signal;0");
    b.set(fed, |t| {
        let DeviceType::PlcSlot(m) = t else { panic!("a slot") };
        let terminals = m.terminals.take().unwrap().terminals().to_vec();
        let group = SupplyGroup { name: "24V".parse().unwrap(), terminals: Vec::new(), channels: vec![0] };
        m.terminals = Some(SlotTerminals::new(terminals, vec![group]).unwrap());
    });
    b.channels(1, feeds);
    b.channels(1, fed);
    let t = Tested::of(b);
    let [out] = t.one(fed).ways.as_slice() else { panic!("{:?}", t.one(fed)) };
    assert_eq!(out.ends, [t.at((feeds, "L+")), t.at((fed, "1"))]);
}

#[test]
fn a_cpu_is_a_load_and_its_supply_a_supply() {
    let mut b = Board::new();
    b.incoming();
    let [cpu, supply] = [K::Plccpu, K::Plcps].map(|k| b.place(1, k));
    b.set(cpu, |t| {
        let DeviceType::PlcSlot(m) = t else { panic!("a slot") };
        (m.supply, m.power) = (volts(24.0, Current::Dc), Some(Watts(12.0)));
    });
    b.wire(1, &[(supply, "L+"), (cpu, "L+")]);
    b.wire(1, &[(supply, "M"), (cpu, "M")]);
    b.carries((cpu, "L+"), "24V");
    b.carries((cpu, "M"), "0V");
    b.dc_24v();
    let t = Tested::of(b);
    let ends = ["L+", "M"].map(|l| t.at((cpu, l))).to_vec();
    let rated = Rated { volts: Some(24.0), dc: Some(true), amps: Some(0.5) };
    assert_eq!(t.one(cpu).kind, Some(Kind::Load(Load { shows: Shows::Works, ends, rated })));
    let Some(Kind::Supply(s)) = &t.one(supply).kind else { panic!("{:?}", t.one(supply)) };
    assert_eq!((s.input, s.output), (["L", "N"].map(|l| t.at((supply, l))), ["L+", "M"].map(|l| t.at((supply, l)))));
    assert_eq!((s.output_volts, s.output_dc), (24.0, true), "by the potential it feeds");
    assert!(t.read.circuit.mains.is_empty(), "24V comes from the supply, not from outside: {:?}", t.read.circuit.mains);
    assert!(matches!(&t.doc.devices()[&supply].device_type, DeviceType::PlcSlot(m) if m.plc_type == PlcType::System(SystemKind::PowerSupply)));
}

#[test]
fn a_sensor_with_a_switched_output_gives_its_plus_or_its_minus() {
    let mut b = Board::new();
    let [pnp, npn, both] = [K::Prox3; 3].map(|k| b.place(1, k));
    b.set(pnp, |t| {
        let DeviceType::Sensor(s) = t else { panic!("a sensor") };
        (s.supply, s.no_load_current) = (volts(24.0, Current::Dc), Some(ecad_model::geometry::units::MilliAmps(10.0)));
    });
    b.set(npn, |t| {
        let DeviceType::Sensor(s) = t else { panic!("a sensor") };
        **s = Sensor { output: Output::Npn, ..(**s).clone() };
    });
    // A contact on a sensor whose output is no contact.
    b.add(1, K::Nc, both);
    let t = Tested::of(b);
    let d = t.one(pnp);
    let ends = ["1", "3"].map(|l| t.at((pnp, l)));
    assert_eq!(d.kind, Some(Kind::FedSensor(Feed { ends, rated: Rated { volts: Some(24.0), dc: Some(true), amps: Some(0.01) } })));
    assert_eq!((t.ways(d), d.unknown.as_slice()), (vec![way("1-4", false, Moves::WithDevice, false)], [].as_slice()));
    assert_eq!(t.ways(t.one(npn)), [way("3-4", false, Moves::WithDevice, false)]);
    assert_eq!(t.one(npn).unknown, [Unknown::Volts, Unknown::Amps]);
    assert!(t.one(both).ways.is_empty() && t.one(both).unknown.contains(&Unknown::Contact), "{:?}", t.one(both));
}
